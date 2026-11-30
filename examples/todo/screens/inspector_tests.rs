use super::*;
use super::super::super::model::Task;
use halcyon::core::app::{UiThreadConfig, spawn_ui_thread};
use halcyon::core::event::{
    KeyCode, KeyState, Modifiers, PhysicalKeyCode, PointerButton, PointerDevice, RawButtonState,
    RawInputEvent, WheelDelta, WindowId,
};
use halcyon::core::layout::Constraints;
use halcyon::core::math::{Point, RectF, Size};
use halcyon::core::scene::{SceneNode, SceneSwapchain};
use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
use halcyon::utils::id::{TreeWidgetId, WidgetInternalId};
use halcyon::widgets::{
    checkbox::Checkbox,
    color_picker_field::ColorPickerField,
    combo_box::ComboBox,
    date_time_picker::{DateTimePicker, DateTimeSelection},
    screen_host::ScreenHost,
    scroll_area::ScrollArea,
    spin_box::SpinBox,
    tag_input::TagInput,
    text_area::TextArea,
};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const FIRST: &str = "Pick up package";
const SECOND: &str = "Review expenses";

#[derive(Clone, Debug, PartialEq)]
struct Field {
    owner: TreeWidgetId,
    instance: WidgetInternalId,
    rect: RectF,
    enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Form {
    owner: TreeWidgetId,
    draft: Task,
    committed: Task,
    fields: Vec<Field>,
    name: RectF,
    completed: RectF,
    notes: RectF,
    action_row: Option<RectF>,
    viewport: RectF,
    scroll: f32,
    actions: Option<[RectF; 3]>,
    action_hits: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Observation {
    rows: [Option<Point>; 2],
    form: Option<Form>,
}

fn caption(nodes: &[SceneNode], label: &str) -> Option<Point> {
    nodes.iter().find_map(|node| match node {
        SceneNode::Text(text) if text.text == label => Some(text.position),
        SceneNode::RetainedFragment(node) => caption(&node.children, label),
        SceneNode::Clip(node) => caption(&node.children, label),
        SceneNode::Layer(node) => caption(&node.children, label),
        SceneNode::Scroll(node) => caption(&node.children, label)
            .map(|p| Point::new(p.x - node.offset.0, p.y - node.offset.1)),
        _ => None,
    })
}

fn center(rect: RectF) -> Point {
    Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
}

fn observe_form(todo: &TodoScreen, tree: &WidgetTree, root: NodeId) -> Option<Form> {
    let model = todo.model.borrow();
    let id = model.current()?;
    let task = model.draft(id)?;
    let children = tree.children(root);
    let &[scroll] = children.as_slice() else {
        return None;
    };
    let &[content] = tree.children(scroll).as_slice() else {
        return None;
    };
    let &[fields_root] = tree.children(content).as_slice() else {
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
    let scroll_y = tree
        .node(scroll)?
        .widget()
        .as_any()
        .downcast_ref::<ScrollArea>()?
        .visual_scroll_y();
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
            field
                .committed_ids()
                .into_iter()
                .eq(task.tags.iter().map(|id| *id as u64))
        } else if let Some(field) = widget.downcast_ref::<TextArea>() {
            field.text() == task.notes
        } else {
            nodes.extend(tree.children(node_id).into_iter().rev());
            continue;
        };
        let enabled = node.widget().focusable();
        if !matches_value
            || rect.width <= 0.0
            || rect.height <= 0.0
            || enabled == task.completed
            || node.widget().capture_eligible() == task.completed
        {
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
        let rects = [
            screen_rect(apply)?,
            screen_rect(cancel)?,
            screen_rect(indicator)?,
        ];
        if rects
            .iter()
            .any(|rect| rect.width <= 0.0 || rect.height <= 0.0)
        {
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
                tree.hit_test(p.x, p.y)
                    .is_some_and(|hit| Some(hit.widget_id) == tree.widget_id_for_node(node))
            })
        }),
    })
}

struct ObservedTodo {
    todo: TodoScreen,
    scenes: Arc<SceneSwapchain>,
    outgoing: mpsc::Sender<Observation>,
    previous: Option<Observation>,
}

impl Screen for ObservedTodo {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.todo.build(cx)
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.on_leave(cx);
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.todo.flush_pending_actions(cx);
        let (Some(tree), Some(frame)) = (cx.tree.as_deref(), self.scenes.latest()) else {
            return;
        };
        let rows = [
            caption(&frame.scene.root, FIRST),
            caption(&frame.scene.root, SECOND),
        ];
        let form = if let Some(inspector) = self
            .todo
            .mounted
            .as_ref()
            .and_then(|m| m.inspector.as_ref())
        {
            let Some(form) = observe_form(&self.todo, tree, inspector.root) else {
                return;
            };
            Some(form)
        } else {
            None
        };
        let observation = Observation { rows, form };
        if self.previous.as_ref() != Some(&observation) {
            self.previous = Some(observation.clone());
            let _ = self.outgoing.send(observation);
        }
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
    let mut config = UiThreadConfig::new(
        todo_theme(false),
        Box::new(FontManagerTextEngine::new_with_system_ui()),
        Constraints::tight(Size::new(1080.0, 660.0)),
    );
    let observed_scenes = Arc::clone(&scenes);
    config.initial_screen = Some(Box::new(move || {
        Box::new(ObservedTodo {
            todo: TodoScreen::new(),
            scenes: observed_scenes,
            outgoing,
            previous: None,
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

    let wait = |label: &str, predicate: &dyn Fn(&Observation) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let state = observed
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|error| panic!("expected {label}: {error}"));
            if predicate(&state) {
                return state;
            }
        }
    };
    let wait_form = |label, predicate: &dyn Fn(&Form) -> bool| {
        wait(label, &|state| state.form.as_ref().is_some_and(predicate))
    };
    let click = |position: Point| {
        for state in [RawButtonState::Pressed, RawButtonState::Released] {
            input
                .send(RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    state,
                    position,
                })
                .unwrap();
        }
    };
    let row = |point: Point| click(Point::new(point.x + 10.0, point.y + 8.0));
    let text = |value: &str| {
        input
            .send(RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                text: value.into(),
                modifiers: Modifiers::default(),
            })
            .unwrap()
    };

    let initial = wait("initial task rows", &|state| {
        state.form.is_none() && state.rows.iter().all(Option::is_some)
    });
    row(initial.rows[0].unwrap());
    let checked = wait_form("initial completed task", &|form| {
        form.draft.title == FIRST && form.draft.completed
    })
    .form
    .unwrap();
    assert!(checked.fields.iter().all(|field| !field.enabled));
    assert!(checked.action_row.is_none(), "Notes ends the clean form");

    for state in [KeyState::Down, KeyState::Up] {
        input
            .send(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::Escape,
                physical_key: PhysicalKeyCode::Escape,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            })
            .unwrap();
    }
    let closed = wait("closed clean inspector", &|state| state.form.is_none());
    row(closed.rows[1].unwrap());
    let open = wait_form("initial open task", &|form| {
        form.draft.title == SECOND && !form.draft.completed
    });
    let open_form = open.form.as_ref().unwrap();
    assert!(open_form.fields.iter().all(|field| field.enabled));
    row(open.rows[0].unwrap());
    let switched = wait_form("retained form showing completed task", &|form| {
        form.draft.id == checked.draft.id
    });
    let switched_form = switched.form.as_ref().unwrap();
    assert_eq!(switched_form.owner, open_form.owner);
    click(center(switched_form.name));
    text("stale completed edit");
    click(center(switched_form.completed));
    let unchecked = wait_form("unchecked draft", &|form| !form.draft.completed)
        .form
        .unwrap();
    assert_eq!(unchecked.draft.title, FIRST);
    assert!(unchecked.committed.completed);
    assert_eq!(
        unchecked
            .fields
            .iter()
            .map(|field| (field.owner, field.instance))
            .collect::<Vec<_>>(),
        switched_form
            .fields
            .iter()
            .map(|field| (field.owner, field.instance))
            .collect::<Vec<_>>()
    );

    click(center(unchecked.name));
    text(" retained draft");
    click(center(unchecked.completed));
    let pending = wait_form("completed draft retaining the pending name", &|form| {
        form.draft.completed && form.draft.title.contains("retained draft")
    });
    let pending_form = pending.form.as_ref().unwrap();
    assert_eq!(pending_form.committed.title, FIRST);
    let after_notes = |form: &Form| {
        let row = form.action_row.unwrap();
        assert!((row.y - form.notes.bottom() - 8.0).abs() < 0.01);
        assert!(form.actions.unwrap().iter().all(|rect| {
            rect.y >= row.y && rect.bottom() <= row.bottom() + 0.01
                && rect.x >= row.x && rect.right() <= row.right()
        }));
    };
    after_notes(pending_form);
    row(pending.rows[1].unwrap());
    let second = wait_form("open task while first draft is pending", &|form| {
        form.draft.title == SECOND
    });
    let second_form = second.form.as_ref().unwrap();
    click(center(second_form.completed));
    let temporarily_checked = wait_form("new completion draft", &|form| {
        form.draft.completed && !form.committed.completed && form.action_hits
    })
    .form
    .unwrap();
    click(center(temporarily_checked.actions.unwrap()[1]));
    let cancelled = wait_form("cancelled completion draft", &|form| {
        !form.draft.completed && form.actions.is_none()
    });
    let cancelled_form = cancelled.form.as_ref().unwrap();
    assert_eq!(cancelled_form.draft, second_form.committed);
    assert!(cancelled_form.fields.iter().all(|field| field.enabled));
    assert!(cancelled_form.action_row.is_none());

    row(cancelled.rows[0].unwrap());
    let restored = wait_form("restored completed draft", &|form| {
        form.draft == pending_form.draft
    });
    assert_eq!(restored.form.as_ref().unwrap().owner, pending_form.owner);

    input
        .send(RawInputEvent::Resize {
            window_id: WindowId::PRIMARY,
            width: 640.0,
            height: 345.0,
        })
        .unwrap();
    let narrow = wait_form("constrained inspector", &|form| {
        form.viewport.width < pending_form.viewport.width
            && form.viewport.height < pending_form.viewport.height
            && form.actions.is_some()
    })
    .form
    .unwrap();
    let buttons = narrow.actions.unwrap();
    after_notes(&narrow);
    assert!(buttons[2].y > buttons[0].y, "status wraps below the action buttons");
    assert!(buttons[0].y >= narrow.viewport.bottom());
    assert!(!narrow.action_hits);
    input
        .send(RawInputEvent::PointerWheel {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            device: PointerDevice::Mouse,
            delta: WheelDelta::Pixels(0.0, -1000.0),
            position: Point::new(narrow.viewport.x + 8.0, narrow.viewport.y + 10.0),
        })
        .unwrap();
    let scrolled = wait_form("scrolled fields and hittable actions", &|form| {
        form.scroll > narrow.scroll && form.action_hits
    });
    let scrolled_form = scrolled.form.as_ref().unwrap();
    after_notes(scrolled_form);
    let visible = scrolled_form.actions.unwrap();
    for (before, after) in buttons.into_iter().zip(visible) {
        assert!((before.y - after.y - (scrolled_form.scroll - narrow.scroll)).abs() < 0.01);
        assert!(after.y >= scrolled_form.viewport.y
            && after.bottom() <= scrolled_form.viewport.bottom() + 0.01);
    }
    click(center(visible[0]));
    let applied = wait_form("applied completed draft", &|form| {
        form.committed == pending_form.draft && form.actions.is_none()
    });
    assert!(applied.form.as_ref().unwrap().action_row.is_none());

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
        table: RectF,
        headers: [Point; 3],
        leading_edge: bool,
        row_title: Point,
        checkbox: Option<(TreeWidgetId, WidgetInternalId, RectF, bool)>,
        selection: usize,
        completed_count: usize,
        move_arrows: [Option<Point>; 2],
    }

    struct ReorderWitness {
        todo: TodoScreen,
        scenes: Arc<SceneSwapchain>,
        observed: mpsc::Sender<(Option<Instant>, Columns)>,
        entered: mpsc::Sender<Instant>,
        watch: mpsc::Receiver<Instant>,
        last_input: Option<Instant>,
        pending: Option<(Instant, Instant)>,
        initial_sent: bool,
    }

    impl Screen for ReorderWitness {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            self.todo.build(cx)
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
            let (Some(frame), Some(tree), Some(mount)) = (
                self.scenes.latest(),
                cx.tree.as_deref(),
                self.todo.mounted.as_ref(),
            ) else {
                return;
            };
            let time = match self.pending {
                Some((time, admitted)) if frame.build_time > admitted => Some(time),
                None if !self.initial_sent => None,
                _ => return,
            };
            let Some(table) = tree.get_absolute_paint_rect(mount.tasks) else {
                return;
            };
            let nodes = &frame.scene.root;
            let [Some(title), Some(priority), Some(due)] =
                ["Task", "Priority", "Due date"].map(|label| caption(nodes, label))
            else {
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
            let list = tree
                .node(mount.tasks)
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<ListView<TaskSource>>()
                .unwrap();
            let leading_edge = draws_rect(
                nodes,
                RectF::new(table.x.floor() + 23.0, table.y, 1.0, 24.0),
            );
            let _ = self.observed.send((
                time,
                Columns {
                    table,
                    headers: [title, priority, due],
                    leading_edge,
                    row_title,
                    checkbox,
                    selection: list.selection_count(),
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
    let mut config = UiThreadConfig::new(
        todo_theme(false),
        Box::new(FontManagerTextEngine::new_with_system_ui()),
        Constraints::tight(Size::new(1280.0, 720.0)),
    );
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

    let initial = observed
        .recv_timeout(Duration::from_secs(5))
        .expect("initial TODO frame")
        .1;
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
            assert_eq!(
                entered_input.recv_timeout(Duration::from_secs(5)).unwrap(),
                sample
            );
        }
        let (ack, frame) = observed
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|error| {
                panic!("routed TODO frame for {state:?} at {position:?}: {error}")
            });
        assert_eq!(ack, Some(time));
        frame
    };
    let press = Some(RawButtonState::Pressed);
    let release = Some(RawButtonState::Released);
    let row = Point::new(initial.row_title.x + 10.0, initial.row_title.y + 6.0);
    send(row, press);
    let selected = send(row, release);
    assert_eq!(selected.selection, 1);
    let original_checkbox = selected
        .checkbox
        .expect("actual Checkbox hit in selected task");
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
    assert!(
        crossing.headers[0].x < selected.headers[0].x,
        "expected the Task drag ghost to move: before={selected:?}, crossing={crossing:?}"
    );
    assert_eq!(crossing.headers[1..], selected.headers[1..]);
    assert!(
        crossing.leading_edge,
        "the mounted Checkbox boundary must not slide"
    );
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
    assert_eq!(
        (edited_checkbox.0, edited_checkbox.1),
        (original_checkbox.0, original_checkbox.1)
    );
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
    let task_up = move_point(54.0);
    send(task_up, press);
    let menu_reordered = send(task_up, release);
    assert!(menu_reordered.headers[0].x < menu_reordered.headers[1].x);
    assert!(menu_reordered.leading_edge);
    println!(
        "mounted TODO header positions before {:?}, across locked boundary {:?}, legal drop {:?}; checkbox {:?} completed {} -> {}",
        selected.headers,
        crossing.headers,
        reordered.headers,
        original_checkbox.2,
        selected.completed_count,
        edited.completed_count
    );

    drop(input);
    worker.join().unwrap();
}
