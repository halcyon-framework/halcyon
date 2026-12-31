use super::*;
use halcyon::{
    core::{
        app::{EngineTicker, compute_absolute_paint_rects, compute_absolute_positions, layout_tree},
        event::{FusedInputEvent, InteractionDomains, PointerButton, PointerDevice, WindowId},
        event_router::EventRouter,
        math::Point,
        rect_authority::LayoutAuthorityGuard,
        theme::{ControlValidationState, Theme},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{actions::ActionRegistry, binding_registry::BindingRegistry},
    widgets::{
        flex::MessageBandStyle,
        readout::{ValueDirection, ValueReadout},
        text_field::TextField,
    },
};
use std::cell::RefCell;

struct Fixture {
    tree:    WidgetTree,
    root:    NodeId,
    ui:      ui::Ui,
    shared:  Shared,
    text:    FontManagerTextEngine,
    ticker:  EngineTicker,
    actions: Rc<RefCell<Vec<Command>>>,
}
impl Fixture {
    fn new(page: Page) -> Self {
        let shared = Model::shared(page);
        let actions = Rc::new(RefCell::new(Vec::new()));
        let send = actions.clone();
        let sink: Actions = Rc::new(move |command| send.borrow_mut().push(command));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let ui = sheets::mount(&mut tree, root, &shared, &sink);
        Self {
            tree,
            root,
            ui,
            shared,
            text: FontManagerTextEngine::new(),
            ticker: EngineTicker::new(web_time::Instant::now()),
            actions,
        }
    }
    fn frame(&mut self, theme: &Theme, size: Size) {
        let model = self.shared.lock().unwrap().clone();
        self.ui.project(&mut self.tree, &model);
        self.ui.project_theme(&mut self.tree, theme, &model);
        self.ticker.begin_frame();
        self.tree.mark_subtree_dirty(self.root);
        let _layout = LayoutAuthorityGuard::enter();
        layout_tree(&mut self.tree, self.root, Constraints::tight(size), theme, &mut self.text, None);
        compute_absolute_positions(&mut self.tree, self.root, Point::zero());
        compute_absolute_paint_rects(&mut self.tree, self.root, Point::zero());
        self.tree.compute_viewports(self.root);
        self.tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, size.width, size.height));
    }
    fn bands(&self) -> Vec<(NodeId, MessageBandStyle)> {
        self.tree
            .iter_nodes()
            .filter_map(|(id, node)| {
                node.widget()
                    .as_any()
                    .downcast_ref::<Flex>()
                    .and_then(|flex| flex.message_band())
                    .map(|style| (id, style))
            })
            .collect()
    }
}

#[test]
fn control_room_feedback_real_bands_readings_and_pending_reversion() {
    for (page, keyed, bands) in [(Page::Anatomy, 0, 3), (Page::Rows, 16, 0), (Page::Forms, 3, 2), (Page::Console, 14, 1)] {
        let mut f = Fixture::new(page);
        let mut first = None;
        for theme in [Theme::dark(), Theme::light(), Theme::dark()] {
            f.frame(&theme, Size::new(1920.0, 1016.0));
            let current: Vec<_> = f
                .tree
                .iter_nodes()
                .filter_map(|(id, node)| {
                    node.widget()
                        .as_any()
                        .downcast_ref::<ValueReadout>()
                        .filter(|reading| reading.row_caption().is_some())
                        .map(|_| f.tree.widget_id_for_node(id).unwrap())
                })
                .collect();
            assert_eq!(current.len(), keyed);
            assert_eq!(f.bands().len(), bands);
            if let Some(first) = &first {
                assert_eq!(&current, first);
            } else {
                first = Some(current);
            }
            for (id, _) in f.bands() {
                let band = f.tree.get_absolute_paint_rect(id).unwrap();
                assert!(band.width > 0.0 && band.height >= 32.0);
                for child in f.tree.children(id) {
                    let rect = f.tree.get_absolute_paint_rect(child).unwrap();
                    assert!(rect.x >= band.x + 3.0 && rect.right() <= band.right() + 0.03 && rect.y >= band.y && rect.bottom() <= band.bottom() + 0.03);
                }
            }
            assert!(f.actions.borrow().is_empty(), "projection never sends an action");
        }
        if page == Page::Rows {
            let readings: Vec<_> = f
                .tree
                .iter_nodes()
                .filter_map(|(_, node)| {
                    node.widget()
                        .as_any()
                        .downcast_ref::<ValueReadout>()
                        .filter(|r| r.is_row() && r.row_caption().is_none())
                })
                .collect();
            for (value, unit, direction) in [
                ("12.40", "bar", ValueDirection::None),
                ("72.60", "bar", ValueDirection::Above),
                ("86.4", "°C", ValueDirection::Above),
                ("31.2", "L/min", ValueDirection::None),
                ("1420", "rpm", ValueDirection::None),
                ("6.85", "bar", ValueDirection::None),
                ("—", "mm/s", ValueDirection::None),
            ] {
                assert!(readings.iter().any(|r| r.value() == value && r.unit() == unit && r.direction() == direction));
            }
            let field = f
                .tree
                .iter_nodes()
                .find_map(|(id, node)| {
                    node.widget()
                        .as_any()
                        .downcast_ref::<TextField>()
                        .filter(|field| field.text() == "58.5")
                        .map(|_| id)
                })
                .unwrap();
            let handle = f.tree.widget_handle::<TextField>(field).unwrap();
            f.tree
                .update_widget(&handle, |field, _| assert!(!field.set_feedback(ControlValidationState::Neutral, true)))
                .unwrap();
            f.shared.lock().unwrap().revert_group(model::Group::Parameters);
            f.frame(&Theme::dark(), Size::new(1920.0, 1016.0));
            assert_eq!(f.tree.read_widget(&handle, |field| field.text().to_owned()).unwrap(), "55.0");
            f.tree
                .update_widget(&handle, |field, _| assert!(!field.set_feedback(ControlValidationState::Neutral, false)))
                .unwrap();
        }
    }
}

#[test]
fn control_room_feedback_alarm_subject_visibility_keeps_the_rest_of_the_pane() {
    let mut f = Fixture::new(Page::Console);
    f.frame(&Theme::dark(), Size::new(1920.0, 1016.0));
    let band = f.bands()[0].0;
    let slot = f.tree.parent(band).unwrap();
    let readout = f
        .tree
        .iter_nodes()
        .find_map(|(id, node)| {
            node.widget()
                .as_any()
                .downcast_ref::<ValueReadout>()
                .filter(|r| r.row_caption() == Some("Polytropic eff."))
                .map(|_| id)
        })
        .unwrap();
    let before = f.tree.get_absolute_paint_rect(readout).unwrap();
    let identity = f.tree.widget_id_for_node(readout);
    f.shared.lock().unwrap().selected_asset = 0;
    f.frame(&Theme::light(), Size::new(1920.0, 1016.0));
    assert!(!f.tree.node(slot).unwrap().widget().focus_branch_visible());
    assert_eq!(f.tree.get_absolute_paint_rect(readout), Some(before));
    f.shared.lock().unwrap().selected_asset = 1;
    f.frame(&Theme::dark(), Size::new(1920.0, 1016.0));
    assert!(f.tree.node(slot).unwrap().widget().focus_branch_visible());
    assert_eq!(f.tree.widget_id_for_node(readout), identity);
    assert_eq!(f.tree.get_absolute_paint_rect(readout), Some(before));
    let button = f
        .tree
        .children(band)
        .into_iter()
        .find(|&id| f.tree.node(id).unwrap().widget().as_any().is::<Button>())
        .unwrap();
    let point = f.tree.get_absolute_paint_rect(button).unwrap().center();
    assert_eq!(f.tree.hit_test(point.x, point.y).unwrap().widget_id, f.tree.widget_id_for_node(button).unwrap());
    let mut registry = ActionRegistry::new();
    halcyon::runtime::builtins::register_builtin_actions(&mut registry);
    let mut bindings: BindingRegistry = registry.binding_registry;
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    for down in [true, false] {
        let event = if down {
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        web_time::Instant::now(),
                pos:         point,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      web_time::Instant::now(),
                pos:       point,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            }
        };
        router.route_input_event(&mut f.tree, event, Some(f.root), &mut f.text, None, domains.primary_state_mut(), &mut bindings);
    }
    assert!(matches!(&f.actions.borrow()[..], [Command::Acknowledge]));
}

fn painted_text(f: &mut Fixture, id: NodeId, theme: &Theme, caption: &str) -> (halcyon::core::scene::TextNode, RectF) {
    use halcyon::core::{
        event::KeyboardAuthorityMode,
        scene::{SceneBuilder, SceneNode},
        widget::PaintContext,
    };
    fn find(nodes: &[SceneNode], clip: RectF, caption: &str) -> Option<(halcyon::core::scene::TextNode, RectF)> {
        for node in nodes {
            let found = match node {
                SceneNode::Text(run) if run.text == caption => Some((run.clone(), clip)),
                SceneNode::Clip(node) => clip.intersection(&node.rect).and_then(|clip| find(&node.children, clip, caption)),
                SceneNode::RetainedFragment(node) => find(&node.children, clip, caption),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }
    let rect = f.tree.get_absolute_paint_rect(id).unwrap();
    let icons = halcyon::core::icons::builtin_registry();
    let timeline = Default::default();
    let interpolated = Default::default();
    let mut scene = SceneBuilder::new();
    let mut hits = Vec::new();
    let mut tips = Vec::new();
    let mut cx = PaintContext::new(
        &f.tree,
        &mut scene,
        theme,
        &mut f.text,
        &icons,
        0,
        &timeline,
        &interpolated,
        &mut hits,
        &mut tips,
        2.0,
        None,
        KeyboardAuthorityMode::Navigation,
    );
    f.tree.node(id).unwrap().widget().paint(&mut cx, rect, &[]);
    find(&scene.build().root, rect, caption).expect("the actual complete reading is emitted")
}

#[test]
fn control_room_feedback_narrow_bands_and_directional_values_keep_complete_runs() {
    use halcyon::core::text_engine::TextEngine;
    for page in [Page::Anatomy, Page::Rows, Page::Console] {
        let mut f = Fixture::new(page);
        if page == Page::Console {
            f.shared.lock().unwrap().acknowledge_all();
        }
        for theme in [Theme::dark(), Theme::light()] {
            for size in [Size::new(1920.0, 1016.0), Size::new(1440.0, 896.0)] {
                f.frame(&theme, size);
                for (band, _) in f.bands() {
                    for child in f.tree.children(band) {
                        if let Some(label) = f.tree.node(child).unwrap().widget().as_any().downcast_ref::<Label>() {
                            if label.text.matches(':').count() == 2 || label.text.contains("°C") {
                                let caption = label.text.clone();
                                let (run, clip) = painted_text(&mut f, child, &theme, &caption);
                                let shaped = f.text.shape_bound_text(&run.text, run.font_size, run.binding.as_ref().unwrap()).unwrap();
                                assert!(
                                    run.position.x >= clip.x && run.position.x + shaped.width <= clip.right() + 0.001,
                                    "whole timestamp or ACK reading: {caption} / {clip:?}"
                                );
                            }
                        }
                        if f.tree.node(child).unwrap().widget().as_any().is::<Button>() {
                            assert_eq!(f.tree.get_flex(child).shrink, 0.0, "the real action keeps its measured natural width");
                            assert_eq!((f.tree.get_absolute_paint_rect(child).unwrap().height * 2.0).round(), 52.0);
                        }
                    }
                }
                if page == Page::Rows {
                    let rows: Vec<_> = f
                        .tree
                        .iter_nodes()
                        .filter_map(|(id, node)| {
                            let r = node.widget().as_any().downcast_ref::<ValueReadout>()?;
                            (r.is_row() && r.row_caption().is_none()).then(|| (id, r.value().to_owned(), r.unit().to_owned(), r.direction()))
                        })
                        .collect();
                    assert_eq!(rows.len(), 7);
                    for (id, value, unit, direction) in rows {
                        let caption = match direction {
                            ValueDirection::Above => format!("▲ {value}"),
                            ValueDirection::Below => format!("▼ {value}"),
                            ValueDirection::None => value,
                        };
                        for caption in [caption, unit] {
                            let (run, clip) = painted_text(&mut f, id, &theme, &caption);
                            let shaped = f.text.shape_bound_text(&run.text, run.font_size, run.binding.as_ref().unwrap()).unwrap();
                            assert!(
                                run.position.x >= clip.x && run.position.x + shaped.width <= clip.right() + 0.001,
                                "complete directional value and unit: {caption} / {clip:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
