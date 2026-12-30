use super::*;
use crate::{
    core::composition::{
        ChoiceAction, ChoiceActionCandidate, ChoiceActionOccurrence, ChoiceActionPopover, ChoiceActionRow, ChoicePopoverRequest, choice_action_popover,
    },
    model::selection_resolver::OptionId,
    widgets::combo_box::ComboBox,
};
use std::collections::VecDeque;

#[path = "../../../../examples/choice_presentation.rs"]
#[allow(dead_code)]
mod actual_example;

fn settle(s: &mut Scenario, time: &mut f64, width: f32, height: f32) -> RetainedSceneTestFrame {
    for _ in 0..8 {
        *time += 0.1;
        s.frames.advance_transition_time(*time);
        let frame = s.frame_once(width, height);
        if !frame.needs_next_frame && !s.frames.transition_layer.timeline().has_active_animations() {
            return frame;
        }
    }
    panic!("HAL-421 ordinary publication did not settle");
}

fn visible<W: Widget>(s: &Scenario, handle: &WidgetHandle<W>) -> Option<RectF> {
    let node = s.f.tree.resolve_widget(handle).ok()?;
    let geometry = s.f.tree.own_presentation_geometry(node, s.scale)?;
    let rect = geometry.rect.translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1);
    rect.intersection(&geometry.clip)?
        .intersection(&geometry.root_viewport)
        .filter(|rect| rect.width > 0.0 && rect.height > 0.0)
}

fn click<W: Widget>(s: &mut Scenario, handle: &WidgetHandle<W>) {
    let point = visible(s, handle).expect("ordinary mounted target is visible").center();
    if let Some((_, body)) = anchored_popover::routing_body(&s.f.tree, Some(s.f.root)) {
        let node = s.f.tree.resolve_widget(handle).unwrap();
        if s.f.tree.is_descendant_or_same(node, body) {
            let hit = s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root));
            let body_rect = s.f.tree.get_rect(body).unwrap();
            assert!(body_rect.contains(point), "ordinary body {body_rect:?} and member {:?} point {point:?}; hit {hit:?}", s.f.tree.own_presentation_geometry(node, s.scale).map(|g| (g.rect, g.clip, g.viewport, g.cumulative_scroll)));
            assert_eq!(hit.map(|(hit, _)| hit.widget_id), Some(id(s, handle)), "actual Popover member hit; body {body_rect:?}");
        }
    }
    s.click(point);
}

fn wheel(s: &mut Scenario, point: Point, x: f32, y: f32) {
    s.raw(RawInputEvent::PointerWheel {
        window_id: WindowId::PRIMARY,
        time:      Instant::now(),
        device:    PointerDevice::Mouse,
        delta:     crate::core::event::WheelDelta::Pixels(x, y),
        position:  point,
    });
}

fn id<W: Widget>(s: &Scenario, handle: &WidgetHandle<W>) -> TreeWidgetId {
    s.f.tree.node(s.f.tree.resolve_widget(handle).unwrap()).unwrap().id
}

fn combo_row(s: &Scenario, handle: &WidgetHandle<ComboBox>, row: usize) -> Point {
    let node = s.f.tree.resolve_widget(handle).unwrap();
    let geometry =
        s.f.tree
            .combo_popup_input_geometry(s.f.tree.node(node).unwrap().id)
            .expect("actual popup input publication");
    assert!(row < geometry.visible_rows);
    let trigger = s.f.tree.get_absolute_paint_rect(node).unwrap();
    Point::new(
        trigger.x + geometry.rows.x + 12.0 - geometry.scroll_offset.0,
        trigger.y + geometry.rows.y + (row as f32 + 0.5) * 24.0 - geometry.scroll_offset.1,
    )
}

/// Same actual Screen source as the public example, with ordinary native-host
/// owner input and retained scene publication, for the existing Metal test.
pub(crate) struct ChoiceGpuWitness {
    _tree:             WidgetTree,
    pub(crate) frames: Vec<(String, RetainedSceneTestFrame)>,
    pub(crate) closed_icon: RectF,
}

pub(crate) fn hal421_render_witness(theme: Theme, width: f32, height: f32, full_workflow: bool) -> ChoiceGpuWitness {
    let mut s = Scenario::new();
    s.f.app.context.theme = theme;
    let screen = actual_example::ChoicePresentationScreen::new();
    let state = screen.state.clone();
    s.f.app.push_screen(Box::new(screen));
    let mut time = 0.0;
    let mut frames = vec![("closed".into(), settle(&mut s, &mut time, width, height))];
    let (combo, trigger, reverse) = {
        let state = state.borrow();
        let mounted = state.mounted.as_ref().unwrap();
        (mounted.passive.clone(), mounted.trigger.trigger().clone(), mounted.reverse.clone())
    };
    let first = OptionId::from_raw(1);
    let second = OptionId::from_raw(2);
    assert_eq!(s.f.tree.read_widget(&combo, ComboBox::selected_option).unwrap(), Some(second));
    assert_eq!(state.borrow().model.passive, second);
    let combo_bounds = visible(&s, &combo).unwrap();
    assert!(combo_bounds.height >= s.f.app.context.theme.geometry.button.height, "the constrained toolbar reserves its actual scrollbar clearance without clipping the control height");
    let closed_icon = {
        fn path_bounds(nodes: &[SceneNode], paths: &mut Vec<RectF>) {
            for node in nodes {
                match node {
                    SceneNode::Path(path) => paths.push(path.path.bounds()),
                    SceneNode::Clip(clip) => path_bounds(&clip.children, paths),
                    SceneNode::Layer(layer) => path_bounds(&layer.children, paths),
                    SceneNode::Scroll(scroll) => path_bounds(&scroll.children, paths),
                    SceneNode::RetainedFragment(fragment) => path_bounds(&fragment.children, paths),
                    _ => {}
                }
            }
        }
        let fragment = s.frames.local_fragment(id(&s, &combo)).unwrap();
        let mut paths = Vec::new();
        path_bounds(&fragment, &mut paths);
        let registry = crate::core::icons::builtin_registry();
        let size = s.f.app.context.theme.geometry.text_field.icon_size;
        let icon = registry.get_for_size(crate::core::icon::IconId::CLOSE, size).unwrap();
        let scale = size / icon.viewbox_width;
        let source = icon.layers[0].path.bounds();
        let actual = paths.iter().find(|bounds| {
            bounds.x > combo_bounds.center().x && bounds.right() < combo_bounds.right()
                && (bounds.width - source.width * scale).abs() < 0.01
                && (bounds.height - source.height * scale).abs() < 0.01
        }).copied().expect("actual trailing stock icon uses the theme's measured icon size");
        println!("HAL421 actual closed choice icon {actual:?}; paths {paths:?}");
        actual
    };
    click(&mut s, &combo);
    frames.push(("passive-popup".into(), settle(&mut s, &mut time, width, height)));
    let row = combo_row(&s, &combo, 0);
    assert!(row.y > combo_bounds.bottom());
    assert_eq!(s.f.tree.hit_test_for_routing_in_root(row.x, row.y, Some(s.f.root)).unwrap().0.widget_id, id(&s, &combo));
    s.click(row);
    settle(&mut s, &mut time, width, height);
    assert_eq!(state.borrow().model.passive, first);
    assert_eq!(state.borrow().model.passive_commits, 1);
    assert_eq!(s.f.tree.read_widget(&combo, ComboBox::selected_option).unwrap(), Some(first));
    click(&mut s, &combo);
    settle(&mut s, &mut time, width, height);
    s.key(KeyCode::Home);
    s.key(KeyCode::Down);
    s.key(KeyCode::Enter);
    settle(&mut s, &mut time, width, height);
    assert_eq!((state.borrow().model.passive, state.borrow().model.passive_commits), (second, 2));
    assert_eq!(s.f.tree.read_widget(&combo, ComboBox::selected_option).unwrap(), Some(second));

    if visible(&s, &trigger).is_none_or(|rect| rect.width < 120.0) {
        let point = visible(&s, &combo).unwrap().center();
        wheel(&mut s, point, -220.0, 0.0);
        settle(&mut s, &mut time, width, height);
        assert!(s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&trigger).unwrap()).0 > 0.0);
    }
    click(&mut s, &trigger);
    frames.push(("action-popup".into(), settle(&mut s, &mut time, width, height)));
    let (handle, first_choice, first_action, disabled_action, selected_choice, refused_choice, last_action) = {
        let state = state.borrow();
        let body = state.mounted.as_ref().unwrap().body.as_ref().expect("actual choice composition opened");
        let rows = body.rows();
        (
            body.handle().clone(),
            rows[0].choice.clone(),
            rows[0].actions[0].1.clone(),
            rows[1].actions[0].1.clone(),
            rows[1].choice.clone(),
            rows[3].choice.clone(),
            rows.last().unwrap().actions[0].1.clone(),
        )
    };
    assert_eq!(handle.status(), PopoverStatus::Open);
    assert_eq!(
        s.f.domains.primary_state().focus_manager.focused(),
        Some(id(&s, &first_choice)),
        "first eligible target, while the second value remains selected"
    );
    assert_eq!(state.borrow().model.associated, second);
    let primary_rect = visible(&s, &first_choice).unwrap();
    let action_rect = visible(&s, &first_action).unwrap();
    assert!(primary_rect.intersection(&action_rect).is_none());
    for (rect, control) in [(primary_rect, &first_choice), (action_rect, &first_action)] {
        for point in [rect.center(), Point::new(rect.right() - 1.0, rect.center().y)] {
            assert_eq!(s.f.tree.hit_test_for_routing_in_root(point.x, point.y, Some(s.f.root)).unwrap().0.widget_id, id(&s, control));
        }
    }
    assert!(!s.f.tree.read_widget(&disabled_action, Button::is_enabled).unwrap());
    assert_eq!(s.f.tree.read_widget(&selected_choice, |button| button.text.clone()).unwrap().unwrap(), "✓ Preset · Forest");
    println!(
        "HAL421 toolbar {width}x{height} trigger={combo_bounds:?} choice={primary_rect:?} action={action_rect:?} disabled={:?}",
        visible(&s, &disabled_action).unwrap()
    );

    if full_workflow {
        // Keyboard traversal to the real action control on the nonselected row.
        s.key(KeyCode::Tab);
        assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &first_action)));
        s.key(KeyCode::Enter);
        frames.push(("independent-pin".into(), settle(&mut s, &mut time, width, height)));
        assert_eq!((state.borrow().model.associated, state.borrow().model.value_writes, state.borrow().model.secondary_effects), (second, 0, 1));
        assert_eq!(state.borrow().model.subjects[0].action_count, 1);
        assert!(state.borrow().model.subjects[0].pinned);
        assert_eq!(handle.status(), PopoverStatus::Open);
        assert_eq!(s.f.tree.read_widget(&first_action, |button| button.text.clone()).unwrap().as_deref(), Some("Unpin"));
        click(&mut s, &disabled_action);
        settle(&mut s, &mut time, width, height);
        assert_eq!(state.borrow().model.secondary_effects, 1);
        click(&mut s, &refused_choice);
        settle(&mut s, &mut time, width, height);
        assert_eq!(state.borrow().model.refusals, 1);
        assert_eq!(handle.status(), PopoverStatus::Open);
        assert_eq!(state.borrow().model.value_writes, 0);

        click(&mut s, &selected_choice);
        settle(&mut s, &mut time, width, height);
        assert_eq!(handle.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
        assert_eq!(state.borrow().model.value_writes, 0);
        click(&mut s, &trigger);
        settle(&mut s, &mut time, width, height);
        let (next, choice) = {
            let state = state.borrow();
            let body = state.mounted.as_ref().unwrap().body.as_ref().unwrap();
            (body.handle().clone(), body.rows()[0].choice.clone())
        };
        click(&mut s, &choice);
        frames.push(("accepted-choice".into(), settle(&mut s, &mut time, width, height)));
        assert_eq!(next.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
        assert_eq!((state.borrow().model.associated, state.borrow().model.value_writes), (first, 1));
        assert!(s.f.tree.read_widget(&trigger, |button| button.text.as_ref().unwrap().contains("Sky")).unwrap());

        click(&mut s, &trigger);
        settle(&mut s, &mut time, width, height);
        let (last, scroll_point, current) = {
            let state = state.borrow();
            let body = state.mounted.as_ref().unwrap().body.as_ref().unwrap();
            (body.rows().last().unwrap().actions[0].1.clone(), visible(&s, &body.rows()[0].choice).unwrap().center(), body.handle().clone())
        };
        assert!(visible(&s, &last).is_none());
        wheel(&mut s, scroll_point, 0.0, -440.0);
        frames.push(("scrolled-actions".into(), settle(&mut s, &mut time, width, height)));
        assert!(s.f.tree.resolve_widget(&last_action).is_err(), "closed occurrence mounts never rebind");
        assert!(s.f.tree.cumulative_scroll_offset(s.f.tree.resolve_widget(&last).unwrap()).1 > 0.0);
        click(&mut s, &last);
        settle(&mut s, &mut time, width, height);
        assert_eq!(state.borrow().model.secondary_effects, 2);
        assert!(state.borrow().model.subjects.last().unwrap().pinned);
        s.key(KeyCode::Escape);
        settle(&mut s, &mut time, width, height);
        assert_eq!(current.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
        assert_eq!((state.borrow().model.associated, state.borrow().model.value_writes, state.borrow().model.secondary_effects), (first, 1, 2));
        click(&mut s, &reverse);
        settle(&mut s, &mut time, width, height);
        assert_eq!(state.borrow().model.subjects.last().unwrap().id, first);
        assert_eq!(state.borrow().model.passive, second);
        assert_eq!(state.borrow().model.passive_commits, 2);
        assert_eq!(state.borrow().model.value_writes, 1);
        println!("HAL421 connected example passive=2/2 associated=1/1 actions=2 refusals=1, exact current pin and scroll outcomes");
    } else {
        s.key(KeyCode::Escape);
        settle(&mut s, &mut time, width, height);
        assert_eq!(handle.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    }
    ChoiceGpuWitness { _tree: s.f.tree, frames, closed_icon }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IndependentAction {
    Toggle,
}

#[derive(Default)]
struct IndependentState {
    trigger:             Option<ChoiceActionPopover>,
    peer:                Option<WidgetHandle<Button>>,
    body:                Option<ChoiceActionOccurrence<IndependentAction>>,
    requests:            VecDeque<ChoicePopoverRequest<IndependentAction>>,
    hold:                bool,
    replace:             bool,
    unoffered:           Option<OptionId>,
    no_eligible:         bool,
    close_after_prepare: bool,
    long:                bool,
    selected:            Option<OptionId>,
    writes:              usize,
    effects:             usize,
    refusals:            usize,
    replacement:         Option<WidgetHandle<Button>>,
    replacement_live:    bool,
    last_opened:         Option<PopoverHandle>,
}

impl IndependentState {
    fn candidate(&self, reversed: bool) -> ChoiceActionCandidate<IndependentAction> {
        let mut rows: Vec<_> = (1..=if self.long { 9 } else { 2 })
            .filter(|number| self.unoffered != Some(OptionId::from_raw(*number)))
            .map(|number| ChoiceActionRow {
                option:  OptionId::from_raw(number),
                name:    format!("Choice {number}"),
                enabled: !self.no_eligible,
                actions: vec![ChoiceAction {
                    action:  IndependentAction::Toggle,
                    name:    "Flag".into(),
                    enabled: !self.no_eligible,
                }],
            })
            .collect();
        if reversed {
            rows.reverse();
        }
        ChoiceActionCandidate::new(rows, self.selected).unwrap()
    }
}

struct IndependentScreen {
    state:     Rc<RefCell<IndependentState>>,
    peer_open: Rc<Cell<bool>>,
}

impl Screen for IndependentScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let peer_open = self.peer_open.clone();
        let (trigger, peer) = cx
            .mount(flex(
                Flex::column().with_align_items(Alignment::Stretch),
                (
                    choice_action_popover("Choose").with_flex(FlexParams::fixed(32.0)),
                    widget(Button::with_text("Open beside Choose").on_click(move || peer_open.set(true)))
                        .with_flex(FlexParams::fixed(32.0))
                        .capture(),
                ),
            ))
            .unwrap();
        let mut state = self.state.borrow_mut();
        state.trigger = Some(trigger);
        state.peer = Some(peer);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let mut state = self.state.borrow_mut();
        if let Some(mut body) = state.body.take() {
            while let Some(request) = body.take_request() {
                state.requests.push_back(request);
            }
            if body.handle().status() == PopoverStatus::Open && std::mem::take(&mut state.replace) {
                body.replace_rows(tree, state.candidate(true)).unwrap();
                let replacement = body.rows().iter().find(|row| row.option == OptionId::from_raw(1)).unwrap().choice.clone();
                state.replacement_live = tree.resolve_widget(&replacement).is_ok();
                state.replacement = Some(replacement);
            }
            if !matches!(body.handle().status(), PopoverStatus::Closed(_)) {
                state.body = Some(body);
            }
        }
        if !state.hold {
            while let Some(request) = state.requests.pop_front() {
                match request {
                    ChoicePopoverRequest::Select(request) => {
                        if !request.admitted(tree) || state.unoffered == Some(request.option()) {
                            state.refusals += 1;
                            continue;
                        }
                        let option = request.option();
                        let changed = state.selected != Some(option);
                        if std::mem::take(&mut state.close_after_prepare) {
                            assert!(request.occurrence().close(tree));
                        }
                        if request.accept_close(tree) {
                            if changed {
                                state.selected = Some(option);
                                state.writes += 1;
                            }
                        } else {
                            state.refusals += 1;
                        }
                    }
                    ChoicePopoverRequest::Action(request) => {
                        if state.unoffered != Some(request.subject()) && request.into_admitted_action(tree).is_some() {
                            state.effects += 1;
                        } else {
                            state.refusals += 1;
                        }
                    }
                }
            }
        }
        if self.peer_open.replace(false) || state.trigger.as_ref().unwrap().take_open_request() {
            let body = state.trigger.as_ref().unwrap().open(tree, state.candidate(false), 244.0, 110.0).unwrap();
            state.last_opened = Some(body.handle().clone());
            state.body = Some(body);
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn independent(long: bool) -> (Scenario, Rc<RefCell<IndependentState>>) {
    let mut s = Scenario::new();
    let state = Rc::new(RefCell::new(IndependentState {
        selected: Some(OptionId::from_raw(2)),
        long,
        ..Default::default()
    }));
    s.f.app.push_screen(Box::new(IndependentScreen {
        state:     state.clone(),
        peer_open: Rc::new(Cell::new(false)),
    }));
    s.settle(360.0, 300.0);
    (s, state)
}

fn independent_open(s: &mut Scenario, state: &Rc<RefCell<IndependentState>>) -> (PopoverHandle, WidgetHandle<Button>, WidgetHandle<Button>) {
    let peer = state.borrow().peer.clone().unwrap();
    click(s, &peer);
    s.settle(360.0, 300.0);
    let state = state.borrow();
    let body = state.body.as_ref().unwrap();
    assert_eq!(body.handle().status(), PopoverStatus::Open);
    let (_, root) = anchored_popover::routing_body(&s.f.tree, Some(s.f.root)).expect("the owned Open occurrence has current routing geometry");
    let actual_body = s.f.tree.get_rect(root).unwrap();
    let row = &body.rows()[0].choice;
    let point = visible(s, row).expect("first ordinary choice visible").center();
    assert!(actual_body.contains(point), "actual occurrence {actual_body:?} must contain first choice {point:?}; anchor {:?}", s.f.tree.get_absolute_paint_rect(s.f.tree.resolve_widget(state.trigger.as_ref().unwrap().trigger()).unwrap()));
    (body.handle().clone(), body.rows()[0].choice.clone(), body.rows()[0].actions[0].1.clone())
}

#[test]
fn hal421_choice_body_current_theme_scrollbar_clearance() {
    use crate::{core::event::PointerRouteOrigin, widgets::scroll_area::ScrollArea};

    let (mut s, state) = independent(true);
    let (handle, choice, action) = independent_open(&mut s, &state);
    let body_root = anchored_popover::routing_body(&s.f.tree, Some(s.f.root)).unwrap().1;
    let action_node = s.f.tree.resolve_widget(&action).unwrap();
    let scroll = std::iter::successors(Some(action_node), |node| s.f.tree.parent(*node))
        .find_map(|node| s.f.tree.widget_handle::<ScrollArea>(node).ok())
        .expect("the original ordinary ScrollArea ancestor");
    let selected = state.borrow().selected;

    let check_clearance = |s: &Scenario, expected: f32| {
        let viewport = visible(s, &scroll).unwrap();
        let primary = visible(s, &choice).unwrap();
        let secondary = visible(s, &action).unwrap();
        let content_height = s.f.tree.read_widget(&scroll, ScrollArea::content_extent_height).unwrap();
        assert!(content_height > viewport.height, "real scrollbar overflow");
        assert!((primary.x - viewport.x - expected).abs() < 0.01, "left clearance follows the current theme: {primary:?}, {viewport:?}");
        assert!((viewport.right() - secondary.right() - expected).abs() < 0.01, "right clearance follows the current theme: {secondary:?}, {viewport:?}");
        assert!(primary.intersection(&secondary).is_none());
        let edge = Point::new(secondary.right() - 1.0, secondary.center().y);
        let (hit, origin) = s.f.tree.hit_test_for_routing_in_root(edge.x, edge.y, Some(s.f.root)).unwrap();
        assert_eq!(hit.widget_id, id(s, &action), "actual right edge must reach the independently mounted action");
        assert!(matches!(origin, PointerRouteOrigin::Regular));
        println!("HAL421 theme clearance={expected} viewport={viewport:?} primary={primary:?} action={secondary:?} content_height={content_height}");
        (viewport, edge)
    };

    let stock = s.f.app.context.theme.clone();
    assert_eq!(stock.scrollbar_geom.thickness + stock.scrollbar_geom.hit_expansion, 16.0);
    check_clearance(&s, 16.0);

    // Both changes go through the shared theme owner while the original
    // occurrence and its ordinary row and scroll mounts remain live.
    for (index, (thickness, expansion)) in [(22.0, 10.0), (26.0, 14.0)].into_iter().enumerate() {
        let mut theme = stock.clone();
        theme.scrollbar_geom.thickness = thickness;
        theme.scrollbar_geom.hit_expansion = expansion;
        s.f.app.context.set_theme(theme);
        // The mounted fixture supplies the ordinary pre-layout theme cut
        // used by ui_loop: consume the owner's change and dirty its tree.
        assert!(s.f.app.context.take_theme_changed());
        s.f.tree.mark_subtree_dirty(s.f.root);
        s.settle(360.0, 300.0);

        assert_eq!(handle.status(), PopoverStatus::Open);
        assert_eq!(anchored_popover::routing_body(&s.f.tree, Some(s.f.root)).unwrap().1, body_root);
        assert_eq!(s.f.tree.resolve_widget(&action).unwrap(), action_node);
        assert_eq!(state.borrow().body.as_ref().unwrap().rows()[0].actions[0].1, action);
        let (viewport, edge) = check_clearance(&s, thickness + expansion);

        // With the former fixed 16-point inset this actual hit band would
        // own the right edge of the action. Its overlay remains published.
        let previous_edge = Point::new(viewport.right() - 17.0, edge.y);
        let (hit, origin) = s.f.tree.hit_test_for_routing_in_root(previous_edge.x, previous_edge.y, Some(s.f.root)).unwrap();
        assert_eq!(hit.widget_id, id(&s, &scroll));
        assert!(matches!(origin, PointerRouteOrigin::Overlay));

        s.click(edge);
        s.settle(360.0, 300.0);
        assert_eq!(state.borrow().effects, index + 1);
        assert_eq!(state.borrow().selected, selected);
        assert_eq!(state.borrow().writes, 0);
        assert_eq!(handle.status(), PopoverStatus::Open);

        // Real track input still controls the ScrollArea, independently of
        // the adjacent action. Return through ordinary wheel input for the
        // next live theme change.
        let track = Point::new(viewport.right() - thickness * 0.5, viewport.bottom() - 2.0);
        let (hit, origin) = s.f.tree.hit_test_for_routing_in_root(track.x, track.y, Some(s.f.root)).unwrap();
        assert_eq!(hit.widget_id, id(&s, &scroll));
        assert!(matches!(origin, PointerRouteOrigin::Overlay));
        let before = s.f.tree.read_widget(&scroll, ScrollArea::target_scroll_y).unwrap();
        s.click(track);
        s.settle(360.0, 300.0);
        let after = s.f.tree.read_widget(&scroll, ScrollArea::target_scroll_y).unwrap();
        assert!(after > before, "actual scrollbar track advances logical scrolling");
        assert!(s.f.tree.read_widget(&scroll, ScrollArea::visual_scroll_y).unwrap() > 0.0);
        assert_eq!(state.borrow().effects, index + 1);
        assert_eq!(state.borrow().selected, selected);
        assert_eq!(handle.status(), PopoverStatus::Open);
        println!("HAL421 actual scrollbar {thickness}+{expansion}: old edge belongs to overlay, action edge accepted once, track target {before}->{after}");
        if index == 0 {
            wheel(&mut s, viewport.center(), 0.0, 440.0);
            s.settle(360.0, 300.0);
            assert!(s.f.tree.read_widget(&scroll, ScrollArea::target_scroll_y).unwrap().abs() < 0.01);
        }
    }

    s.key(KeyCode::Escape);
    s.settle(360.0, 300.0);
    assert_eq!(handle.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    assert_eq!((state.borrow().selected, state.borrow().writes, state.borrow().effects), (selected, 0, 2));
}

#[test]
fn hal421_original_request_occurrence_member_focus_and_once_only_settlement() {
    let (mut s, state) = independent(false);
    let peer = state.borrow().peer.clone().unwrap();
    let (old, choice, action) = independent_open(&mut s, &state);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &choice)));
    assert_eq!(state.borrow().selected, Some(OptionId::from_raw(2)));
    s.key(KeyCode::Tab);
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &action)));
    s.key(KeyCode::Enter);
    s.key(KeyCode::Enter);
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().effects, 2, "two separate admitted activations retain their own intents");
    assert_eq!(old.status(), PopoverStatus::Open);
    s.key(KeyCode::Escape);
    s.settle(360.0, 300.0);
    assert_eq!(old.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &peer)));
    assert_eq!(state.borrow().effects, 2);

    let (original, original_choice, _) = independent_open(&mut s, &state);
    state.borrow_mut().hold = true;
    click(&mut s, &original_choice);
    // Both real input sequences reach the owner before the deferred settlement.
    s.key(KeyCode::Escape);
    s.settle(360.0, 300.0);
    assert_eq!(original.status(), PopoverStatus::Closed(PopoverCloseReason::Escape));
    assert_eq!(state.borrow().requests.len(), 1);
    let (successor, successor_choice, _) = independent_open(&mut s, &state);
    assert_ne!(original_choice, successor_choice);
    let mut foreign_tree = WidgetTree::new();
    let foreign_node = foreign_tree.create_root(Box::new(Button::with_text("Foreign choice")), None, 0);
    let foreign = foreign_tree.widget_handle::<Button>(foreign_node).unwrap();
    let base = s.f.app.base_screen_node.unwrap();
    anchored_popover::update_base(&s.f.app, &mut s.f.tree, base, |tree| {
        assert!(successor.admits_control(tree, &successor_choice));
        assert!(!successor.admits_control(tree, &foreign));
        assert!(!successor.admits_control(tree, &peer));
        assert!(!successor.admits_control(tree, &original_choice));
        assert!(!original.admits_control(tree, &successor_choice));
    });
    if let Some(ChoicePopoverRequest::Select(request)) = state.borrow().requests.front() {
        assert_eq!(request.control(), &original_choice);
        assert!(!request.admitted(&s.f.tree));
        assert!(!request.admitted(&WidgetTree::new()));
    } else {
        panic!("original pointer choice recorded");
    }
    state.borrow_mut().hold = false;
    s.settle(360.0, 300.0);
    assert!(state.borrow().requests.is_empty());
    assert_eq!(state.borrow().writes, 0);
    assert_eq!(successor.status(), PopoverStatus::Open);

    state.borrow_mut().hold = true;
    click(&mut s, &successor_choice);
    state.borrow_mut().replace = true;
    s.settle(360.0, 300.0);
    let replacement = state.borrow().replacement.clone().unwrap();
    assert_ne!(replacement, successor_choice);
    assert!(state.borrow().replacement_live);
    assert!(s.f.tree.resolve_widget(&successor_choice).is_err());
    assert_eq!(state.borrow().requests.len(), 1);
    state.borrow_mut().hold = false;
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().writes, 0);
    if successor.status() == PopoverStatus::Open {
        s.key(KeyCode::Escape);
        s.settle(360.0, 300.0);
    }

    let (current, choice, _) = independent_open(&mut s, &state);
    state.borrow_mut().unoffered = Some(OptionId::from_raw(1));
    click(&mut s, &choice);
    s.settle(360.0, 300.0);
    assert_eq!(current.status(), PopoverStatus::Open);
    assert_eq!(state.borrow().writes, 0);
    state.borrow_mut().unoffered = None;
    state.borrow_mut().close_after_prepare = true;
    click(&mut s, &choice);
    s.settle(360.0, 300.0);
    assert_eq!(current.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
    assert_eq!(state.borrow().writes, 0, "refused exact close after pure preparation cannot publish");

    let (current, choice, _) = independent_open(&mut s, &state);
    click(&mut s, &choice);
    s.settle(360.0, 300.0);
    assert_eq!(current.status(), PopoverStatus::Closed(PopoverCloseReason::Requested));
    assert_eq!((state.borrow().selected, state.borrow().writes), (Some(OptionId::from_raw(1)), 1));
    let (current, _, action) = independent_open(&mut s, &state);
    click(&mut s, &action);
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().effects, 3);
    s.click(Point::new(350.0, 290.0));
    s.settle(360.0, 300.0);
    assert_eq!(current.status(), PopoverStatus::Closed(PopoverCloseReason::OutsidePress));
    assert_eq!(state.borrow().effects, 3);
    assert_eq!(state.borrow().writes, 1);
}

#[test]
fn hal421_current_member_visibility_disabled_retirement_and_navigation() {
    let (mut s, state) = independent(true);
    let (first, choice, _) = independent_open(&mut s, &state);
    state.borrow_mut().hold = true;
    click(&mut s, &choice);
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().requests.len(), 1);
    let point = visible(&s, &choice).unwrap().center();
    wheel(&mut s, point, 0.0, -400.0);
    s.settle(360.0, 300.0);
    assert!(visible(&s, &choice).is_none());
    state.borrow_mut().hold = false;
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().writes, 0);
    assert_eq!(first.status(), PopoverStatus::Open);
    s.key(KeyCode::Escape);
    s.settle(360.0, 300.0);

    let (current, choice, _) = independent_open(&mut s, &state);
    state.borrow_mut().hold = true;
    click(&mut s, &choice);
    s.settle(360.0, 300.0);
    s.f.tree.request_widget_enabled_handle(&choice, false).unwrap();
    crate::core::widget_availability::apply_pending_widget_availability(
        &mut s.f.tree,
        &mut s.f.router,
        &mut s.f.fusion,
        s.f.domains.primary_state_mut(),
        &mut s.f.app.context.registry.binding_registry,
        &mut s.f.text,
    );
    state.borrow_mut().hold = false;
    s.settle(360.0, 300.0);
    assert_eq!(state.borrow().writes, 0);
    assert!(!current.admits_control(&s.f.tree, &choice), "outside the owning Screen update always refuses");
    if current.status() == PopoverStatus::Open {
        s.key(KeyCode::Escape);
        s.settle(360.0, 300.0);
    }

    let (current, choice, _) = independent_open(&mut s, &state);
    let held = visible(&s, &choice).unwrap().center();
    s.pointer(held, true);
    state.borrow_mut().replace = true;
    s.settle(360.0, 300.0);
    s.pointer(held, false);
    s.settle(360.0, 300.0);
    assert!(s.f.tree.resolve_widget(&choice).is_err());
    assert_eq!(state.borrow().writes, 0, "held release cannot select a replacement row");
    assert!(state.borrow().requests.is_empty());
    if current.status() == PopoverStatus::Open {
        s.key(KeyCode::Escape);
        s.settle(360.0, 300.0);
    }

    state.borrow_mut().long = false;
    let (current, _, _) = independent_open(&mut s, &state);
    let trigger = state.borrow().trigger.as_ref().unwrap().trigger().clone();
    for _ in 0..5 {
        s.key(KeyCode::Tab);
        s.settle(360.0, 300.0);
        if current.status() != PopoverStatus::Open {
            break;
        }
    }
    assert_eq!(current.status(), PopoverStatus::Closed(PopoverCloseReason::FocusLeft));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &trigger)), "ordinary focus exit keeps the new target instead of the previous peer");
    state.borrow_mut().no_eligible = true;
    let peer = state.borrow().peer.clone().unwrap();
    click(&mut s, &peer);
    s.settle(360.0, 300.0);
    assert!(!anchored_popover::admitted(&s.f.tree));
    assert_eq!(state.borrow().last_opened.as_ref().unwrap().status(), PopoverStatus::Closed(PopoverCloseReason::PlacementUnavailable));
    assert_eq!(s.f.domains.primary_state().focus_manager.focused(), Some(id(&s, &peer)));
    assert_eq!(state.borrow().writes, 0);
}
