use super::{super::super::model::Task, *};
use halcyon::{
    core::{
        app::{UiThreadConfig, spawn_ui_thread},
        event::{KeyCode, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WheelDelta, WindowId},
        layout::Constraints,
        math::{Point, RectF, Size},
        paint::LAYER_OVERLAY,
        scene::{SceneNode, SceneSwapchain, ZIndex},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        checkbox::Checkbox,
        color_picker_field::ColorPickerField,
        combo_box::ComboBox,
        date_time_picker::{DateTimePicker, DateTimeSelection},
        screen_host::ScreenHost,
        scroll_area::ScrollArea,
        spin_box::SpinBox,
        tag_input::TagInput,
        text_area::TextArea,
    },
};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const FIRST: &str = "Pick up package";
const SECOND: &str = "Review expenses";

#[derive(Clone, Debug, PartialEq)]
struct Field {
    owner:    TreeWidgetId,
    instance: WidgetInternalId,
    rect:     RectF,
    enabled:  bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Form {
    owner:       TreeWidgetId,
    draft:       Task,
    committed:   Task,
    fields:      Vec<Field>,
    name:        RectF,
    completed:   RectF,
    notes:       RectF,
    action_row:  Option<RectF>,
    viewport:    RectF,
    scroll:      f32,
    actions:     Option<[RectF; 3]>,
    action_hits: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Observation {
    input:                     Option<Instant>,
    rows:                      [Option<Point>; 2],
    focused:                   Option<TaskId>,
    current:                   Option<TaskId>,
    focused_visible:           bool,
    focused_completed:         Option<bool>,
    selection:                 usize,
    editor_revision:           u64,
    table:                     (TreeWidgetId, TreeWidgetId, RectF),
    cells:                     Vec<(TreeWidgetId, WidgetInternalId, RectF)>,
    priority:                  [Option<ChoiceCell>; 2],
    readonly_priority_caption: Option<Point>,
    second_done:               Option<RectF>,
    second_task:               Task,
    priority_header:           Option<Point>,
    priority_popup_option:     Option<Point>,
    priority_sorted:           bool,
    form:                      Option<Form>,
    open_filter:               Option<Point>,
    all_filter:                Option<Point>,
    actions:                   Option<Point>,
    reopen_action:             Option<Point>,
}

#[derive(Clone, Debug, PartialEq)]
struct ChoiceCell {
    owner: TreeWidgetId,
    rect:  RectF,
    value: String,
    open:  bool,
}

fn caption(nodes: &[SceneNode], label: &str) -> Option<Point> {
    caption_with_layer(nodes, label, 0)
}

fn caption_with_layer(nodes: &[SceneNode], label: &str, min_z: ZIndex) -> Option<Point> {
    nodes.iter().find_map(|node| match node {
        SceneNode::Text(text) if text.text == label && text.z_index >= min_z => Some(text.position),
        SceneNode::RetainedFragment(node) => caption_with_layer(&node.children, label, min_z),
        SceneNode::Clip(node) => caption_with_layer(&node.children, label, min_z),
        SceneNode::Layer(node) => caption_with_layer(&node.children, label, min_z),
        SceneNode::Scroll(node) => caption_with_layer(&node.children, label, min_z).map(|p| Point::new(p.x - node.offset.0, p.y - node.offset.1)),
        _ => None,
    })
}

fn center(rect: RectF) -> Point {
    Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
}

fn observe_form(todo: &TodoScreen, tree: &WidgetTree, root: NodeId) -> Option<Form> {
    let model = todo.model.borrow();
    let id = todo.inspected?;
    let task = model.draft(id)?;
    let children = tree.children(root);
    let &[scroll] = children.as_slice() else {
        return None;
    };
    let &[content] = tree.children(scroll).as_slice() else {
        return None;
    };
    let &[group] = tree.children(content).as_slice() else {
        return None;
    };
    let &[fields_root] = tree.children(group).as_slice() else {
        return None;
    };
    let field_children = tree.children(fields_root);
    let (notes, action_row) = match (model.has_draft(id), field_children.as_slice()) {
        (true, &[.., notes, row]) => (notes, Some(row)),
        (false, &[.., notes]) => (notes, None),
        _ => return None,
    };
    if !tree.node(notes)?.widget().as_any().is::<TextArea>() {
        return None;
    }

    let screen_rect = |node| {
        let (sx, sy) = tree.cumulative_scroll_offset(node);
        Some(tree.get_absolute_paint_rect(node)?.translate(-sx, -sy))
    };

    let viewport = tree.get_absolute_paint_rect(scroll)?;
    if viewport.width <= 0.0 || viewport.height <= 0.0 {
        return None;
    }
    let scroll_y = tree.node(scroll)?.widget().as_any().downcast_ref::<ScrollArea>()?.visual_scroll_y();

    let mut fields = Vec::new();
    let mut name = None;
    let mut completed = None;
    let mut choice_captions = Vec::new();
    let mut nodes = vec![scroll];
    while let Some(node_id) = nodes.pop() {
        let node = tree.node(node_id)?;
        let widget = node.widget().as_any();
        let rect = screen_rect(node_id)?;

        let matches_value = if let Some(field) = widget.downcast_ref::<TextField>() {
            name = Some(rect);
            field.text() == task.title
        } else if let Some(field) = widget.downcast_ref::<ComboBox>() {
            choice_captions.push(field.input_text());
            true
        } else if let Some(field) = widget.downcast_ref::<Checkbox>() {
            if !node.widget().focusable() || field.is_checked() != task.completed {
                return None;
            }
            completed = Some(rect);
            continue;
        } else if let Some(field) = widget.downcast_ref::<ColorPickerField>() {
            let [r, g, b] = task.color;
            field.hex_string() == format!("#{r:02X}{g:02X}{b:02X}")
        } else if let Some(field) = widget.downcast_ref::<DateTimePicker>() {
            use chrono::Datelike;
            matches!(field.value(), DateTimeSelection::Date(date)
                if date.year == task.due.year() && u32::from(date.month) == task.due.month()
                    && u32::from(date.day) == task.due.day())
        } else if let Some(field) = widget.downcast_ref::<SpinBox>() {
            field.value() == i64::from(task.estimate)
        } else if let Some(field) = widget.downcast_ref::<TagInput>() {
            field.committed_ids().into_iter().eq(task.tags.iter().map(|id| *id as u64))
        } else if let Some(field) = widget.downcast_ref::<TextArea>() {
            field.text() == task.notes
        } else {
            nodes.extend(tree.children(node_id).into_iter().rev());
            continue;
        };

        let enabled = node.widget().focusable();
        if !matches_value || rect.width <= 0.0 || rect.height <= 0.0 || enabled == task.completed || node.widget().capture_eligible() == task.completed {
            return None;
        }

        fields.push(Field {
            owner: node.id(),
            instance: node.widget().id(),
            rect,
            enabled,
        });
    }

    if fields.len() != 8 || choice_captions != [task.project.name(), task.priority.name()] {
        return None;
    }

    let actions = if let Some(row) = action_row {
        let row_children = tree.children(row);
        let &[apply, cancel, indicator] = row_children.as_slice() else {
            return None;
        };
        let rects = [screen_rect(apply)?, screen_rect(cancel)?, screen_rect(indicator)?];
        if rects.iter().any(|rect| rect.width <= 0.0 || rect.height <= 0.0) {
            return None;
        }

        Some(([apply, cancel], rects))
    } else {
        None
    };

    Some(Form {
        owner: tree.widget_id_for_node(root)?,
        draft: task.clone(),
        committed: model.task(id)?.clone(),
        fields,
        name: name?,
        completed: completed?,
        notes: screen_rect(notes)?,
        action_row: action_row.and_then(screen_rect),
        viewport,
        scroll: scroll_y,
        actions: actions.map(|(_, rects)| rects),
        action_hits: actions.is_some_and(|(nodes, rects)| {
            nodes.into_iter().zip(rects).all(|(node, rect)| {
                let p = center(rect);
                tree.hit_test(p.x, p.y).is_some_and(|hit| Some(hit.widget_id) == tree.widget_id_for_node(node))
            })
        }),
    })
}

struct ObservedTodo {
    todo:         TodoScreen,
    scenes:       Arc<SceneSwapchain>,
    outgoing:     mpsc::Sender<Observation>,
    watch:        mpsc::Receiver<Instant>,
    entered:      mpsc::Sender<Instant>,
    complete:     mpsc::Receiver<TaskId>,
    requested:    Option<Instant>,
    pending:      Option<(Instant, Instant)>,
    last_input:   Option<Instant>,
    initial_sent: bool,
}

impl Screen for ObservedTodo {
    fn action_definitions(&self) -> &[ActionDefinition] {
        self.todo.action_definitions()
    }

    fn default_action_request(&self, id: ActionId) -> Option<ActionRequest> {
        self.todo.default_action_request(id)
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        self.todo.evaluate_action(request, subject)
    }

    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.todo.execute_action(cx, request, subject)
    }

    fn complete_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.todo.complete_action(cx, request, subject)
    }

    fn evaluate_action_confirmation(&self, request: &ActionRequest, subject: &ActionSubject) -> ActionClaim {
        self.todo.evaluate_action_confirmation(request, subject)
    }

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.todo.mount(cx);
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.on_leave(cx);
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::PointerDown { time, .. }
        | FusedInputEvent::PointerUp { time, .. }
        | FusedInputEvent::PointerMove { time, .. }
        | FusedInputEvent::DragStart { time, .. }
        | FusedInputEvent::DragUpdate { time, .. }
        | FusedInputEvent::DragEnd { time, .. }
        | FusedInputEvent::KeyDown { time, .. }
        | FusedInputEvent::KeyUp { time, .. }
        | FusedInputEvent::TextInput { time, .. }
        | FusedInputEvent::Scroll { time, .. } = event
            && self.last_input != Some(*time)
        {
            self.last_input = Some(*time);
            if self.requested.is_none() {
                self.requested = self.watch.try_recv().ok();
            }
            if self.requested == Some(*time) {
                self.requested = None;
                self.pending = Some((*time, Instant::now()));
            }
            let _ = self.entered.send(*time);
        }

        self.todo.handle_input(event, cx)
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Ok(task) = self.complete.try_recv() {
            self.todo
                .settle_task_command(cx, TaskCommand::SetCompleted(true), TaskTargets::Context(Rc::from([task])));
        }

        self.todo.flush_pending_actions(cx);

        let (Some(tree), Some(frame), Some(mount)) = (cx.tree.as_deref(), self.scenes.latest(), self.todo.mounted.as_ref()) else {
            return;
        };
        let input = match self.pending {
            Some((time, admitted)) if frame.build_time > admitted => Some(time),
            None if !self.initial_sent => None,
            _ => return,
        };
        if tree.node(tree.root().unwrap()).is_none_or(|node| node.dirty_layout) {
            return;
        }

        let completed = tree.resolve_widget(&mount.footer.counts[3]).unwrap();
        let trailing = tree.get_absolute_paint_rect(completed).unwrap();
        let stats = tree.parent(completed).expect("mounted passive readout row");
        let footer = tree.parent(stats).expect("readouts belong to the existing bottom status row");
        let band = tree.get_absolute_paint_rect(footer).unwrap();
        assert!(
            (trailing.right() - (band.right() - cx.app.theme.padding.m)).abs() < 0.01,
            "readouts use the trailing band edge through the ordinary spacer: {trailing:?}, {band:?}"
        );

        let rows = [caption(&frame.scene.root, FIRST), caption(&frame.scene.root, SECOND)];
        let form = if let Some(inspector) = self.todo.mounted.as_ref().and_then(|m| m.inspector.as_ref()) {
            let root = tree.resolve_widget(&inspector.root).unwrap();
            let Some(form) = observe_form(&self.todo, tree, root) else {
                return;
            };
            Some(form)
        } else {
            None
        };

        let task_root = tree.resolve_widget(mount.tasks.handle()).unwrap();
        let task_body = mount.tasks.body_node(tree).unwrap();
        let body = tree.get_absolute_paint_rect(task_body).unwrap();
        if rows.iter().flatten().any(|point| point.y < body.y || point.y >= body.bottom()) {
            return;
        }

        let mut cells = Vec::new();
        let mut priority = [None, None];
        let mut second_done = None;
        let mut nodes = vec![task_root];
        while let Some(node) = nodes.pop() {
            let mounted = tree.node(node).unwrap();
            let widget = mounted.widget();
            let choice = widget.as_any().downcast_ref::<ComboBox>();
            if choice.is_some() || widget.as_any().is::<DateTimePicker>() || widget.as_any().is::<Checkbox>() {
                let (x, y) = tree.cumulative_scroll_offset(node);
                let rect = tree.get_absolute_paint_rect(node).unwrap().translate(-x, -y);
                if let Some(row) = rows
                    .iter()
                    .position(|point| point.is_some_and(|point| point.y >= rect.y && point.y < rect.bottom()))
                {
                    if let Some(choice) = choice {
                        priority[row] = Some(ChoiceCell {
                            owner: mounted.id(),
                            rect,
                            value: choice.input_text().into(),
                            open: choice.wants_scroll(),
                        });
                    }
                    if widget.as_any().is::<Checkbox>() {
                        if row == 1 {
                            second_done = Some(rect);
                        }
                    } else {
                        cells.push((mounted.id(), widget.id(), rect));
                    }
                }
            }
            nodes.extend(tree.children(node));
        }

        if !self.initial_sent && (rows.iter().any(Option::is_none) || priority[1].is_none() || cells.len() < 2) {
            return;
        }

        let planner = self.todo.model.borrow();
        let readonly_priority_caption = if planner.task(TaskId(1)).is_some_and(|task| task.completed) {
            rows[1].zip(caption(&frame.scene.root, "Priority")).and_then(|(row, header)| {
                fn in_lane(nodes: &[SceneNode], text: &str, row: Point, header: Point) -> Option<Point> {
                    nodes.iter().find_map(|node| match node {
                        SceneNode::Text(label) if label.text == text && (label.position.x - header.x).abs() < 0.1 && (label.position.y - row.y).abs() < 4.0 => {
                            Some(label.position)
                        }
                        SceneNode::RetainedFragment(fragment) => in_lane(&fragment.children, text, row, header),
                        SceneNode::Clip(clip) => in_lane(&clip.children, text, row, header),
                        SceneNode::Layer(layer) => in_lane(&layer.children, text, row, header),
                        SceneNode::Scroll(scroll) => in_lane(
                            &scroll.children,
                            text,
                            Point::new(row.x + scroll.offset.0, row.y + scroll.offset.1),
                            Point::new(header.x + scroll.offset.0, header.y + scroll.offset.1),
                        )
                        .map(|p| Point::new(p.x - scroll.offset.0, p.y - scroll.offset.1)),
                        _ => None,
                    })
                }

                in_lane(&frame.scene.root, planner.task(TaskId(1)).unwrap().priority.name(), row, header)
            })
        } else {
            None
        };

        let (focused, priority_sorted, selection) = tree
            .read_widget(mount.tasks.handle(), |list| {
                (list.focused_row().map(|id| TaskId(id.raw())), list.applied_sort().is_some_and(|sort| !sort.spec.terms.is_empty()), list.selection_count())
            })
            .unwrap();
        let actions = tree
            .node(tree.resolve_widget(&mount.toolbar.actions).unwrap())
            .unwrap()
            .widget()
            .focusable()
            .then(|| center(tree.get_absolute_paint_rect(tree.resolve_widget(&mount.toolbar.actions).unwrap()).unwrap()));

        let observation = Observation {
            input,
            rows,
            form,
            cells,
            priority,
            readonly_priority_caption,
            second_done,
            second_task: planner.task(TaskId(1)).unwrap().clone(),
            priority_header: caption(&frame.scene.root, "Priority"),
            priority_popup_option: caption_with_layer(&frame.scene.root, "Low", LAYER_OVERLAY),
            priority_sorted,
            focused,
            current: planner.current(),
            focused_visible: focused.is_some_and(|id| planner.contains_visible(id)),
            focused_completed: focused.and_then(|id| planner.task(id)).map(|task| task.completed),
            selection,
            editor_revision: planner.editor_revision(),
            table: (tree.widget_id_for_node(task_root).unwrap(), tree.widget_id_for_node(task_body).unwrap(), tree.get_absolute_paint_rect(task_body).unwrap()),
            open_filter: caption(&frame.scene.root, "Open"),
            all_filter: caption(&frame.scene.root, "All"),
            actions,
            reopen_action: caption(&frame.scene.root, "Reopen"),
        };

        let _ = self.outgoing.send(observation);
        self.pending = None;
        self.initial_sent = true;
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        self.todo.update(tree);
    }
    fn mark_rebuild(&mut self) {
        self.todo.mark_rebuild();
    }

    fn take_rebuild_flag(&mut self) -> bool {
        self.todo.take_rebuild_flag()
    }
}

#[test]
fn inspector_mounted_todo_projects_completion_and_scrolls_draft_actions_after_notes() {
    let scenes = SceneSwapchain::new();
    let (input, events) = mpsc::channel();
    let (outgoing, observed) = mpsc::channel();
    let (watch, requests) = mpsc::channel();
    let (entered, entered_input) = mpsc::channel();
    let (complete, completion) = mpsc::channel();
    let mut config =
        UiThreadConfig::new(todo_theme(false), Box::new(FontManagerTextEngine::new_with_system_ui()), Constraints::tight(Size::new(1080.0, 660.0)));
    let observed_scenes = Arc::clone(&scenes);

    config.initial_screen = Some(Box::new(move || {
        Box::new(ObservedTodo {
            todo: TodoScreen::new(),
            scenes: observed_scenes,
            outgoing,
            watch: requests,
            entered,
            complete: completion,
            requested: None,
            pending: None,
            last_input: None,
            initial_sent: false,
        })
    }));

    let worker = spawn_ui_thread(
        config,
        || {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            (tree, root)
        },
        events,
        scenes,
    );

    let required = Cell::new(None);
    let clock = Cell::new(Instant::now() - Duration::from_secs(60));
    let pointer = Cell::new(Point::new(16.0, 16.0));

    let wait = |label: &str, predicate: &dyn Fn(&Observation) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);

        loop {
            let state = observed
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|error| panic!("expected {label}: {error}"));
            if required.get().is_none_or(|time| state.input.is_some_and(|actual| actual >= time)) && predicate(&state) {
                return state;
            }
        }
    };

    let wait_form = |label, predicate: &dyn Fn(&Form) -> bool| wait(label, &|state| state.form.as_ref().is_some_and(predicate));

    let entered_at = |time| loop {
        let actual = entered_input.recv_timeout(Duration::from_secs(5)).unwrap();
        if actual == time {
            break;
        }
    };

    let send = |events: Vec<RawInputEvent>, time, position| {
        required.set(Some(time));
        watch.send(time).unwrap();
        for event in events {
            input.send(event).unwrap();
        }

        entered_at(time);
        for offset in 1..=2 {
            let sample = time + Duration::from_millis(offset);
            input
                .send(RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time: sample,
                    device: PointerDevice::Mouse,
                    position,
                    delta: (0.0, 0.0),
                })
                .unwrap();
            entered_at(sample);
        }

        clock.set(time + Duration::from_millis(2));
        pointer.set(position);
    };

    let press = |time, position, state| RawInputEvent::PointerButton {
        window_id: WindowId::PRIMARY,
        time,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        state,
        position,
    };

    let click = |position: Point| {
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![
                press(time, position, RawButtonState::Pressed),
                press(time + Duration::from_millis(1), position, RawButtonState::Released),
            ],
            time + Duration::from_millis(1),
            position,
        );
    };

    let row = |point: Point| {
        let position = Point::new(point.x + 10.0, point.y + 8.0);
        let time = clock.get() + Duration::from_millis(250);
        let mut events = Vec::new();
        for offset in [0, 30] {
            events.push(press(time + Duration::from_millis(offset), position, RawButtonState::Pressed));
            events.push(press(time + Duration::from_millis(offset + 1), position, RawButtonState::Released));
        }

        send(events, time + Duration::from_millis(31), position);
    };

    let text = |value: &str| {
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time,
                text: value.into(),
                modifiers: Modifiers::default(),
            }],
            time,
            pointer.get(),
        );
    };

    let raw_key = |time, key_code, physical_key, state, modifiers| RawInputEvent::Key {
        window_id: WindowId::PRIMARY,
        time,
        key_code,
        physical_key,
        reservation: None,
        state,
        repeat: false,
        modifiers,
    };

    let key = |code, physical| {
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![
                raw_key(time, code, physical, KeyState::Down, Modifiers::default()),
                raw_key(time + Duration::from_millis(1), code, physical, KeyState::Up, Modifiers::default()),
            ],
            time + Duration::from_millis(1),
            pointer.get(),
        );
    };

    let initial = wait("initial task rows", &|state| state.form.is_none() && state.rows.iter().all(Option::is_some));
    assert_eq!(initial.cells.len(), 2, "only the open row mounts Choice and Date");
    assert!(initial.priority[0].is_none());

    let open_priority = center(initial.priority[1].as_ref().unwrap().rect);
    let row_delta = initial.rows[1].unwrap().y - initial.rows[0].unwrap().y;
    click(Point::new(open_priority.x, open_priority.y - row_delta));
    let readonly = wait("routed click on completed Priority", &|state| state.focused == Some(TaskId(9)));
    assert!(readonly.priority[0].is_none() && readonly.priority_popup_option.is_none());

    click(Point::new(initial.rows[0].unwrap().x + 10.0, initial.rows[0].unwrap().y + 8.0));
    let selected = wait("single selection without an inspector", &|state| state.form.is_none() && state.focused == Some(TaskId(9)) && state.selection == 1);
    assert_eq!(selected.table, initial.table);
    assert_eq!(selected.cells, initial.cells);

    let second_point = Point::new(selected.rows[1].unwrap().x + 10.0, selected.rows[1].unwrap().y + 8.0);
    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            raw_key(
                time,
                KeyCode::Control,
                PhysicalKeyCode::ControlLeft,
                KeyState::Down,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
            press(time + Duration::from_millis(1), second_point, RawButtonState::Pressed),
            press(time + Duration::from_millis(2), second_point, RawButtonState::Released),
            raw_key(time + Duration::from_millis(3), KeyCode::Control, PhysicalKeyCode::ControlLeft, KeyState::Up, Modifiers::default()),
        ],
        time + Duration::from_millis(3),
        second_point,
    );
    let toggled = wait("Ctrl toggle without an inspector", &|state| state.form.is_none() && state.focused == Some(TaskId(1)) && state.selection == 2);
    assert_eq!(toggled.table, initial.table);
    assert_eq!(toggled.cells, initial.cells);

    let first_point = Point::new(toggled.rows[0].unwrap().x + 10.0, toggled.rows[0].unwrap().y + 8.0);
    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            raw_key(
                time,
                KeyCode::Shift,
                PhysicalKeyCode::ShiftLeft,
                KeyState::Down,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ),
            press(time + Duration::from_millis(1), first_point, RawButtonState::Pressed),
        ],
        time + Duration::from_millis(1),
        first_point,
    );
    let armed = wait("Shift press without reveal", &|state| state.form.is_none());
    assert_eq!(armed.table, initial.table);
    assert_eq!(armed.cells, initial.cells);

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time,
            device: PointerDevice::Mouse,
            position: second_point,
            delta: (second_point.x - first_point.x, second_point.y - first_point.y),
        }],
        time,
        second_point,
    );
    let dragged = wait("Shift range drag without reveal", &|state| state.form.is_none() && state.selection == 2);
    assert_eq!(dragged.table, initial.table);
    assert_eq!(dragged.cells, initial.cells);

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            press(time, second_point, RawButtonState::Released),
            raw_key(time + Duration::from_millis(1), KeyCode::Shift, PhysicalKeyCode::ShiftLeft, KeyState::Up, Modifiers::default()),
        ],
        time + Duration::from_millis(1),
        second_point,
    );

    key(KeyCode::Home, PhysicalKeyCode::Home);
    let navigated = wait("row navigation without reveal", &|state| state.form.is_none() && state.focused == Some(TaskId(9)));
    assert_eq!(navigated.table, initial.table);

    key(KeyCode::Enter, PhysicalKeyCode::Enter);
    let checked = wait_form("initial completed task", &|form| form.draft.title == FIRST && form.draft.completed)
        .form
        .unwrap();
    assert!(checked.fields.iter().all(|field| !field.enabled));
    assert!(checked.action_row.is_none(), "Notes ends the clean form");

    key(KeyCode::Escape, PhysicalKeyCode::Escape);
    let closed = wait("closed clean inspector", &|state| state.form.is_none());
    click(Point::new(closed.rows[1].unwrap().x + 10.0, closed.rows[1].unwrap().y + 8.0));
    let focused = wait("single selection stays closed after Escape", &|state| state.form.is_none() && state.focused == Some(TaskId(1)));
    row(focused.rows[1].unwrap());
    let open = wait_form("initial open task", &|form| form.draft.title == SECOND && !form.draft.completed);
    let open_form = open.form.as_ref().unwrap();
    assert!(open_form.fields.iter().all(|field| field.enabled));

    click(Point::new(open.rows[0].unwrap().x + 10.0, open.rows[0].unwrap().y + 8.0));
    let pinned = wait("focus changes without retargeting the open form", &|state| {
        state.focused == Some(TaskId(9)) && state.form.as_ref().is_some_and(|form| form.draft.title == SECOND)
    });
    let revision = pinned.editor_revision;
    row(pinned.rows[0].unwrap());
    let switched = wait_form("retained form showing completed task", &|form| form.draft.id == checked.draft.id);
    let switched_form = switched.form.as_ref().unwrap();
    assert_eq!(switched.editor_revision, revision, "explicit retarget also projects with an unchanged editor revision");
    assert_eq!(switched_form.owner, open_form.owner);

    click(center(switched_form.name));
    text("stale completed edit");
    click(center(switched_form.completed));
    let unchecked = wait_form("unchecked draft", &|form| !form.draft.completed);
    assert!(unchecked.priority[0].is_none(), "pending reopen leaves table Priority read-only");
    let unchecked = unchecked.form.unwrap();
    assert_eq!(unchecked.draft.title, FIRST);
    assert!(unchecked.committed.completed);
    assert_eq!(
        unchecked.fields.iter().map(|field| (field.owner, field.instance)).collect::<Vec<_>>(),
        switched_form.fields.iter().map(|field| (field.owner, field.instance)).collect::<Vec<_>>()
    );

    click(center(unchecked.name));
    text(" retained draft");
    click(center(unchecked.completed));
    let pending = wait_form("completed draft retaining the pending name", &|form| form.draft.completed && form.draft.title.contains("retained draft"));
    let pending_form = pending.form.as_ref().unwrap();
    assert_eq!(pending_form.committed.title, FIRST);

    let after_notes = |form: &Form| {
        let row = form.action_row.unwrap();
        assert!((row.y - form.notes.bottom() - 8.0).abs() < 0.01);
        assert!(
            form.actions
                .unwrap()
                .iter()
                .all(|rect| { rect.y >= row.y && rect.bottom() <= row.bottom() + 0.01 && rect.x >= row.x && rect.right() <= row.right() })
        );
    };

    after_notes(pending_form);

    click(Point::new(pending.rows[1].unwrap().x + 10.0, pending.rows[1].unwrap().y + 8.0));
    let pinned = wait("dirty inspected task survives a new focus", &|state| {
        state.focused == Some(TaskId(1)) && state.form.as_ref().is_some_and(|form| form.draft == pending_form.draft)
    });
    assert_eq!(pinned.form.as_ref().unwrap().owner, pending_form.owner);

    key(KeyCode::Escape, PhysicalKeyCode::Escape);
    let dismissed = wait("row Escape dismisses the dirty form and preserves its draft", &|state| state.form.is_none());
    click(Point::new(dismissed.rows[1].unwrap().x + 10.0, dismissed.rows[1].unwrap().y + 8.0));
    let selected = wait("single selection after dirty dismissal stays closed", &|state| state.form.is_none() && state.focused == Some(TaskId(1)));
    row(selected.rows[1].unwrap());
    let second = wait_form("open task while first draft is pending", &|form| form.draft.title == SECOND);
    let second_form = second.form.as_ref().unwrap();

    click(center(second_form.name));
    text(" cancel draft");
    click(center(second_form.completed));
    let temporarily_checked = wait_form("new completion draft", &|form| {
        form.draft.completed && !form.committed.completed && form.action_hits && form.draft.title.contains("cancel draft")
    })
    .form
    .unwrap();

    click(center(temporarily_checked.actions.unwrap()[1]));
    let cancelled = wait_form("cancelled completion draft", &|form| !form.draft.completed && form.actions.is_none());
    let cancelled_form = cancelled.form.as_ref().unwrap();
    assert_eq!(cancelled_form.draft, second_form.committed);
    assert!(cancelled_form.fields.iter().all(|field| field.enabled));
    assert!(cancelled_form.action_row.is_none());

    row(cancelled.rows[0].unwrap());
    let restored = wait_form("restored completed draft", &|form| form.draft == pending_form.draft);
    assert_eq!(restored.form.as_ref().unwrap().owner, second_form.owner);

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            RawInputEvent::Resize {
                window_id: WindowId::PRIMARY,
                width:     640.0,
                height:    345.0,
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: pointer.get(),
                delta: (0.0, 0.0),
            },
        ],
        time,
        pointer.get(),
    );
    let narrow = wait_form("constrained inspector", &|form| {
        form.viewport.width < pending_form.viewport.width && form.viewport.height < pending_form.viewport.height && form.actions.is_some()
    })
    .form
    .unwrap();
    let buttons = narrow.actions.unwrap();
    after_notes(&narrow);
    assert!(buttons[2].y > buttons[0].y, "status wraps below the action buttons");
    assert!(buttons[0].y >= narrow.viewport.bottom());
    assert!(!narrow.action_hits);

    let time = clock.get() + Duration::from_millis(250);
    let wheel_point = Point::new(narrow.viewport.x + 8.0, narrow.viewport.y + 10.0);
    send(
        vec![RawInputEvent::PointerWheel {
            window_id: WindowId::PRIMARY,
            time,
            device: PointerDevice::Mouse,
            delta: WheelDelta::Pixels(0.0, -1000.0),
            position: wheel_point,
        }],
        time,
        wheel_point,
    );
    let scrolled = wait_form("scrolled fields and hittable actions", &|form| form.scroll > narrow.scroll && form.action_hits);
    let scrolled_form = scrolled.form.as_ref().unwrap();
    after_notes(scrolled_form);
    let visible = scrolled_form.actions.unwrap();
    for (before, after) in buttons.into_iter().zip(visible) {
        assert!((before.y - after.y - (scrolled_form.scroll - narrow.scroll)).abs() < 0.01);
        assert!(after.y >= scrolled_form.viewport.y && after.bottom() <= scrolled_form.viewport.bottom() + 0.01);
    }

    click(center(visible[0]));
    let applied = wait_form("applied completed draft", &|form| form.committed == pending_form.draft && form.actions.is_none());
    assert!(applied.form.as_ref().unwrap().action_row.is_none());

    let task = pending_form.draft.id;
    assert_eq!(applied.focused, Some(task));
    assert_eq!(applied.current, Some(task));
    assert_eq!(applied.focused_completed, Some(true));
    assert!(applied.actions.is_some());
    let label_hit = |point: Point| Point::new(point.x + 4.0, point.y + 8.0);
    click(label_hit(applied.open_filter.unwrap()));
    let hidden = wait("focused task hidden by the Open filter", &|state| !state.focused_visible);
    assert_eq!(hidden.focused, Some(task));
    assert_eq!(hidden.selection, applied.selection);
    assert_eq!(hidden.current, None);
    assert!(hidden.actions.is_none());
    assert!(hidden.form.is_none());

    click(label_hit(hidden.all_filter.unwrap()));
    let visible_again = wait("retained focus visible after removing the filter", &|state| state.focused_visible);
    assert_eq!(visible_again.focused, Some(task));
    assert_eq!(visible_again.selection, hidden.selection);
    assert_eq!(visible_again.current, Some(task));
    assert!(visible_again.form.is_none());
    click(visible_again.actions.expect("Actions is enabled for the restored task"));
    let menu = wait("restored task's Actions menu", &|state| state.reopen_action.is_some());
    assert!(menu.form.is_none());
    click(label_hit(menu.reopen_action.unwrap()));
    let reopened = wait("Actions reopens the restored task", &|state| state.focused_completed == Some(false));
    assert_eq!(reopened.focused, Some(task));
    assert_eq!(reopened.current, Some(task));
    assert!(reopened.form.is_none());
    println!("TODO Actions recovered retained focus {task:?} after filtering and reopened it without an inspector");

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            RawInputEvent::Resize {
                window_id: WindowId::PRIMARY,
                width:     1080.0,
                height:    660.0,
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: pointer.get(),
                delta: (0.0, 0.0),
            },
        ],
        time,
        pointer.get(),
    );
    let wide = wait("restored task table size", &|state| state.table.2 == initial.table.2);
    row(wide.rows[1].unwrap());
    let form = wait_form("open second task inspector", &|form| form.committed.id == TaskId(1));
    click(center(form.form.unwrap().name));
    text(" pending");
    let drafted = wait_form("pending name before table completion", &|form| form.draft.title.contains("pending"));
    let choice = drafted.priority[1].as_ref().unwrap();
    let original_priority = choice.value.clone();
    click(center(choice.rect));
    let popup =
        wait("open task Priority popup", &|state| state.priority[1].as_ref().is_some_and(|choice| choice.open) && state.priority_popup_option.is_some());
    let old_option = label_hit(popup.priority_popup_option.unwrap());
    let pending_title = drafted.form.unwrap().draft.title;

    // Settle the ordinary app command while Choice owns a live popup. A pointer
    // click on DONE would first exercise ordinary outside-dismissal routing.
    complete.send(TaskId(1)).unwrap();
    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![RawInputEvent::PointerMoved {
            window_id: WindowId::PRIMARY,
            time,
            device: PointerDevice::Mouse,
            position: pointer.get(),
            delta: (0.0, 0.0),
        }],
        time,
        pointer.get(),
    );
    let completed = wait("live Choice withdrawn by completion", &|state| {
        state.second_task.completed && state.priority[1].is_none() && state.priority_popup_option.is_none()
    });
    assert_eq!(completed.second_task.priority.name(), original_priority);
    assert!(completed.readonly_priority_caption.is_some(), "completed row retains its actual read-only Priority in the header-aligned data lane");
    assert_eq!(completed.form.unwrap().draft.title, pending_title);

    click(old_option);
    let stale = wait("routed press at the former option", &|_| true);
    assert_eq!(stale.second_task, completed.second_task);
    assert!(stale.priority[1].is_none());

    click(label_hit(stale.open_filter.unwrap()));
    let hidden = wait("completed task filtered out", &|state| state.rows[1].is_none());
    click(label_hit(hidden.all_filter.unwrap()));
    let restored = wait("completed task restored", &|state| state.second_done.is_some());
    assert_eq!(restored.second_task, completed.second_task);
    assert!(restored.priority[1].is_none());
    assert!(restored.readonly_priority_caption.is_some(), "filtered/restored completed row retains its read-only Priority caption");

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            RawInputEvent::Resize {
                window_id: WindowId::PRIMARY,
                width:     720.0,
                height:    660.0,
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: pointer.get(),
                delta: (0.0, 0.0),
            },
        ],
        time,
        pointer.get(),
    );
    let caption_narrow =
        wait("read-only Priority after narrow reflow", &|state| state.table.2.width < restored.table.2.width && state.readonly_priority_caption.is_some());
    assert_eq!(caption_narrow.second_task, completed.second_task);
    assert!(caption_narrow.priority[1].is_none());
    assert_eq!((caption_narrow.table.0, caption_narrow.table.1), (restored.table.0, restored.table.1));

    let time = clock.get() + Duration::from_millis(250);
    send(
        vec![
            RawInputEvent::Resize {
                window_id: WindowId::PRIMARY,
                width:     1080.0,
                height:    660.0,
            },
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position: pointer.get(),
                delta: (0.0, 0.0),
            },
        ],
        time,
        pointer.get(),
    );
    let restored = wait("read-only Priority after wide reflow", &|state| state.table.2 == restored.table.2 && state.readonly_priority_caption.is_some());
    assert_eq!(restored.second_task, completed.second_task);
    assert!(restored.priority[1].is_none());

    click(center(restored.second_done.unwrap()));
    let reopened = wait("DONE reopens the task and restores its actual Choice", &|state| !state.second_task.completed && state.priority[1].is_some());
    let choice = reopened.priority[1].as_ref().unwrap();
    assert_eq!(choice.value, original_priority);

    click(center(choice.rect));
    let popup = wait("reopened task admits a Choice option", &|state| state.priority_popup_option.is_some());
    click(label_hit(popup.priority_popup_option.unwrap()));
    let changed = wait("Choice commits an ordinary change after reopen", &|state| state.second_task.priority.name() == "Low");

    click(label_hit(changed.priority_header.unwrap()));
    let sorted = wait("ordinary Priority header sort", &|state| state.priority_sorted && state.priority[1].is_some());
    let wheel_point = center(sorted.table.2);
    let mut notes_target = None;

    for (delta, visible, label) in [
        (-1400.0, false, "scroll away from the edited task"),
        (1400.0, true, "scroll back to the same edited task"),
    ] {
        let time = clock.get() + Duration::from_millis(250);
        send(
            vec![RawInputEvent::PointerWheel {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, delta),
                position: wheel_point,
            }],
            time,
            wheel_point,
        );
        let state = wait(label, &|state| state.priority[1].is_some() == visible);
        assert_eq!(state.second_task, changed.second_task);
        assert_eq!((state.table.0, state.table.1), (initial.table.0, initial.table.1));
        if let Some(choice) = &state.priority[1] {
            assert_eq!(choice.value, "Low");
        }
        notes_target = Some(state);
    }

    let restored = notes_target.unwrap();
    assert!(restored.rows[1].is_some());
    row(restored.rows[1].unwrap());
    let notes_form = wait_form("Notes attached to the actual subject", &|form| form.draft.id == TaskId(1));
    let before_notes = notes_form.form.as_ref().unwrap().draft.notes.clone();

    let scroll_notes = |form: &Form| {
        let time = clock.get() + Duration::from_millis(250);
        let point = Point::new(form.viewport.x + 8.0, form.viewport.y + 10.0);
        send(
            vec![RawInputEvent::PointerWheel {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                delta: WheelDelta::Pixels(0.0, -1000.0),
                position: point,
            }],
            time,
            point,
        );
    };

    scroll_notes(notes_form.form.as_ref().unwrap());
    let reachable = wait_form("reachable Notes and actions", &|form| {
        center(form.notes).y >= form.viewport.y && center(form.notes).y < form.viewport.bottom() && form.action_hits
    });
    let owners = reachable
        .form
        .as_ref()
        .unwrap()
        .fields
        .iter()
        .map(|field| (field.owner, field.instance))
        .collect::<Vec<_>>();

    click(center(reachable.form.as_ref().unwrap().notes));
    text(" typed first");
    key(KeyCode::Enter, PhysicalKeyCode::Enter);
    text("typed second");
    let edited = wait_form("multiline Notes reaches the subject draft", &|form| form.draft.notes.contains("typed first\ntyped second") && form.action_hits);
    let edited = edited.form.unwrap();
    assert_eq!(edited.fields.iter().map(|field| (field.owner, field.instance)).collect::<Vec<_>>(), owners, "accepted Notes input preserves current mounts");
    assert_eq!(edited.committed.notes, before_notes);

    click(center(edited.actions.unwrap()[1]));
    let cancelled = wait_form("Notes Cancel consumes the batch without replay", &|form| form.draft.notes == before_notes && form.actions.is_none());

    click(center(cancelled.form.as_ref().unwrap().notes));
    text(" applied notes");
    let pending_notes = wait_form("new Notes input on the same session", &|form| form.draft.notes.contains("applied notes") && form.action_hits);
    let notes_value = pending_notes.form.as_ref().unwrap().draft.notes.clone();
    click(center(pending_notes.form.as_ref().unwrap().actions.unwrap()[0]));
    let applied_notes = wait_form("Notes Apply publishes the exact owned value", &|form| form.committed.notes == notes_value && form.actions.is_none());
    assert_eq!(applied_notes.form.unwrap().draft.notes, notes_value);

    println!(
        "TODO inspector viewports {:?} and {:?}; field scroll {}; reachable action and indicator rects {:?} below Notes {:?}",
        pending_form.viewport,
        narrow.viewport,
        scrolled.form.as_ref().unwrap().scroll,
        visible,
        scrolled_form.notes
    );

    drop(input);
    worker.join().unwrap();
}

#[test]
fn mounted_todo_completion_column_reorder_lock() {
    use halcyon::core::event::FusedInputEvent;

    fn draws_rect(nodes: &[SceneNode], rect: RectF) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Rect(node) => node.rect == rect,
            SceneNode::RetainedFragment(node) => draws_rect(&node.children, rect),
            SceneNode::Clip(node) => draws_rect(&node.children, rect),
            SceneNode::Layer(node) => draws_rect(&node.children, rect),
            _ => false,
        })
    }

    #[derive(Debug)]
    struct Columns {
        table:           RectF,
        headers:         [Point; 3],
        leading_edge:    bool,
        row_title:       Point,
        checkbox:        Option<(TreeWidgetId, WidgetInternalId, RectF, bool)>,
        selection:       usize,
        completed_count: usize,
        move_arrows:     [Option<Point>; 2],
    }

    struct ReorderWitness {
        todo:         TodoScreen,
        scenes:       Arc<SceneSwapchain>,
        observed:     mpsc::Sender<(Option<Instant>, Columns)>,
        entered:      mpsc::Sender<Instant>,
        watch:        mpsc::Receiver<Instant>,
        last_input:   Option<Instant>,
        pending:      Option<(Instant, Instant)>,
        initial_sent: bool,
    }

    impl Screen for ReorderWitness {
        fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
            self.todo.mount(cx);
        }

        fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
            if let FusedInputEvent::PointerDown { time, .. }
            | FusedInputEvent::PointerMove { time, .. }
            | FusedInputEvent::PointerUp { time, .. }
            | FusedInputEvent::DragStart { time, .. }
            | FusedInputEvent::DragUpdate { time, .. }
            | FusedInputEvent::DragEnd { time, .. } = event
                && self.last_input != Some(*time)
            {
                self.last_input = Some(*time);
                if let Ok(watch) = self.watch.try_recv() {
                    assert_eq!(watch, *time);
                    self.pending = Some((*time, Instant::now()));
                }
                let _ = self.entered.send(*time);
            }

            self.todo.handle_input(event, cx)
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            self.todo.flush_pending_actions(cx);

            let (Some(frame), Some(tree), Some(mount)) = (self.scenes.latest(), cx.tree.as_deref(), self.todo.mounted.as_ref()) else {
                return;
            };
            let time = match self.pending {
                Some((time, admitted)) if frame.build_time > admitted => Some(time),
                None if !self.initial_sent => None,
                _ => return,
            };
            let Some(table) = tree.get_absolute_paint_rect(tree.resolve_widget(mount.tasks.handle()).unwrap()) else {
                return;
            };
            let nodes = &frame.scene.root;
            let [Some(title), Some(priority), Some(due)] = ["Task", "Priority", "Due date"].map(|label| caption(nodes, label)) else {
                return;
            };
            let Some(row_title) = caption(nodes, FIRST) else {
                return;
            };

            let checkbox_at = Point::new(table.x + 12.0, row_title.y + 6.0);
            let checkbox = (|| {
                let hit = tree.hit_test(checkbox_at.x, checkbox_at.y)?;
                let id = tree.find_node_by_widget_id(hit.widget_id)?;
                let widget = tree.node(id)?.widget();
                let checkbox = widget.as_any().downcast_ref::<Checkbox>()?;
                let (sx, sy) = tree.cumulative_scroll_offset(id);
                let rect = tree.get_absolute_paint_rect(id)?.translate(-sx, -sy);
                Some((hit.widget_id, widget.id(), rect, checkbox.is_checked()))
            })();
            let leading_edge = draws_rect(nodes, RectF::new(table.x.floor() + 23.0, table.y, 1.0, 24.0));

            let _ = self.observed.send((
                time,
                Columns {
                    table,
                    headers: [title, priority, due],
                    leading_edge,
                    row_title,
                    checkbox,
                    selection: tree.read_widget(mount.tasks.handle(), ListView::selection_count).unwrap(),
                    completed_count: self.todo.model.borrow().counts().completed,
                    move_arrows: [caption(nodes, "▲"), caption(nodes, "▼")],
                },
            ));
            self.initial_sent = true;
            self.pending = None;
        }

        fn update(&mut self, tree: &mut WidgetTree) {
            self.todo.update(tree);
        }

        fn take_rebuild_flag(&mut self) -> bool {
            self.todo.take_rebuild_flag()
        }
    }

    let scenes = SceneSwapchain::new();
    let (input, events) = mpsc::channel();
    let (outgoing, observed) = mpsc::channel();
    let (entered, entered_input) = mpsc::channel();
    let (watch, requests) = mpsc::channel();
    let mut config =
        UiThreadConfig::new(todo_theme(false), Box::new(FontManagerTextEngine::new_with_system_ui()), Constraints::tight(Size::new(1280.0, 720.0)));
    let observed_scenes = Arc::clone(&scenes);

    config.initial_screen = Some(Box::new(move || {
        Box::new(ReorderWitness {
            todo: TodoScreen::new(),
            scenes: observed_scenes,
            observed: outgoing,
            entered,
            watch: requests,
            last_input: None,
            pending: None,
            initial_sent: false,
        })
    }));

    let worker = spawn_ui_thread(
        config,
        || {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            (tree, root)
        },
        events,
        scenes,
    );

    let initial = observed.recv_timeout(Duration::from_secs(5)).expect("initial TODO frame").1;
    let mut time = Instant::now() - Duration::from_secs(16);
    let mut pointer = initial.row_title;

    let mut send = |position: Point, state: Option<RawButtonState>| {
        // Separate distinct press sequences without waiting on wall-clock time.
        time += Duration::from_millis(250);
        let event = match state {
            Some(state) => RawInputEvent::PointerButton {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                state,
                position,
            },
            None => RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time,
                device: PointerDevice::Mouse,
                position,
                delta: (position.x - pointer.x, position.y - pointer.y),
            },
        };

        pointer = position;
        watch.send(time).unwrap();
        input.send(event).unwrap();

        let entered = entered_input
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|error| panic!("TODO input {state:?} at {position:?}: {error}"));
        assert_eq!(entered, time);

        // A stationary sample supplies a frame that began after admission.
        // The next sample lets the swapchain reader observe that publication.
        for next in 1..=2 {
            let sample = time + Duration::from_millis(next);
            input
                .send(RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time: sample,
                    device: PointerDevice::Mouse,
                    position,
                    delta: (0.0, 0.0),
                })
                .unwrap();
            assert_eq!(entered_input.recv_timeout(Duration::from_secs(5)).unwrap(), sample);
        }

        let (ack, frame) = observed
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|error| panic!("routed TODO frame for {state:?} at {position:?}: {error}"));
        assert_eq!(ack, Some(time));

        frame
    };

    let press = Some(RawButtonState::Pressed);
    let release = Some(RawButtonState::Released);
    let row = Point::new(initial.row_title.x + 10.0, initial.row_title.y + 6.0);
    send(row, press);
    let selected = send(row, release);
    assert_eq!(selected.selection, 1);
    let original_checkbox = selected.checkbox.expect("actual Checkbox hit in selected task");
    assert_eq!(original_checkbox.2.width, 24.0);
    assert!(original_checkbox.3 && selected.leading_edge);

    let header = |x| Point::new(x, selected.table.y + 12.0);
    let done = header(selected.table.x + 12.0);
    let title = header(selected.headers[0].x + 12.0);
    let priority = header(selected.headers[1].x + 12.0);
    send(done, press);
    let direct_drag = send(priority, None);
    assert_eq!(direct_drag.headers, selected.headers);
    assert!(direct_drag.leading_edge);
    let direct_drop = send(priority, release);
    assert_eq!(direct_drop.headers, selected.headers);

    send(title, press);
    let crossing = send(header(selected.table.x + 4.0), None);
    assert!(crossing.headers[0].x < selected.headers[0].x, "expected the Task drag ghost to move: before={selected:?}, crossing={crossing:?}");
    assert_eq!(crossing.headers[1..], selected.headers[1..]);
    assert!(crossing.leading_edge, "the mounted Checkbox boundary must not slide");
    let clamped = send(header(selected.table.x + 4.0), release);
    assert_eq!(clamped.headers, selected.headers);
    assert_eq!(clamped.checkbox, Some(original_checkbox));

    send(priority, press);
    let legal_target = header(selected.headers[0].x + 8.0);
    send(legal_target, None);
    let reordered = send(legal_target, release);
    assert!(reordered.headers[1].x < reordered.headers[0].x);
    assert!(reordered.headers[0].x < reordered.headers[2].x);
    assert!(reordered.leading_edge);
    assert_eq!(reordered.checkbox, Some(original_checkbox));
    assert_eq!(reordered.selection, selected.selection);

    send(center(original_checkbox.2), press);
    let edited = send(center(original_checkbox.2), release);
    assert_eq!(edited.completed_count + 1, selected.completed_count);
    let edited_checkbox = edited.checkbox.expect("checkbox remains reachable");
    assert_eq!((edited_checkbox.0, edited_checkbox.1), (original_checkbox.0, original_checkbox.1));
    assert!(!edited_checkbox.3);
    assert_eq!(edited.selection, selected.selection);

    let settings = header(edited.table.right() - 16.0);
    send(settings, press);
    let menu = send(settings, release);
    let panel_rows = edited.table.y + 28.0;
    let [Some(up), Some(down)] = menu.move_arrows else {
        panic!("column configuration must show legal moves: {menu:?}");
    };
    assert!(up.y >= panel_rows + 48.0, "Priority cannot move above DONE");
    assert!(down.y >= panel_rows + 24.0, "DONE cannot move down");
    let move_point = |y| Point::new(up.x + 4.0, panel_rows + y);
    for blocked in [move_point(18.0), move_point(30.0)] {
        send(blocked, press);
        assert_eq!(send(blocked, release).headers, reordered.headers);
    }

    let task_up = Point::new(up.x + 4.0, up.y + 6.0);
    send(task_up, press);
    let menu_reordered = send(task_up, release);
    assert!(menu_reordered.headers[0].x < menu_reordered.headers[1].x);
    assert!(menu_reordered.leading_edge);

    println!(
        "mounted TODO header positions before {:?}, across locked boundary {:?}, legal drop {:?}; checkbox {:?} completed {} -> {}",
        selected.headers, crossing.headers, reordered.headers, original_checkbox.2, selected.completed_count, edited.completed_count
    );

    drop(input);
    worker.join().unwrap();
}
