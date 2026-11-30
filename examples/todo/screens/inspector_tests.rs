use super::*;
use crate::model::Task;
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
    action_host: RectF,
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
    let &[host, scroll] = children.as_slice() else {
        return None;
    };
    let action_host = tree.get_absolute_paint_rect(host)?;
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
        let (sx, sy) = tree.cumulative_scroll_offset(node_id);
        let rect = tree.get_absolute_paint_rect(node_id)?.translate(-sx, -sy);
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
    let actions = if model.has_draft(id) {
        let row = *tree.children(host).first()?;
        let row_children = tree.children(row);
        let &[apply, cancel, indicator] = row_children.as_slice() else {
            return None;
        };
        let rects = [
            tree.get_absolute_paint_rect(apply)?,
            tree.get_absolute_paint_rect(cancel)?,
            tree.get_absolute_paint_rect(indicator)?,
        ];
        if rects
            .iter()
            .any(|rect| rect.width <= 0.0 || rect.height <= 0.0)
        {
            return None;
        }
        Some(([apply, cancel], rects))
    } else {
        if !tree.children(host).is_empty() || action_host.height != 0.0 {
            return None;
        }
        None
    };
    Some(Form {
        owner: tree.widget_id_for_node(root)?,
        draft: task.clone(),
        committed: model.task(id)?.clone(),
        fields,
        name: name?,
        completed: completed?,
        action_host,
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
fn inspector_mounted_todo_projects_completion_and_keeps_draft_actions_above_scroll() {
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
    assert_eq!(checked.action_host.height, 0.0);
    assert_eq!(checked.action_host.y, checked.viewport.y);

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
    assert_eq!(cancelled_form.action_host.height, 0.0);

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
            && form.action_hits
    })
    .form
    .unwrap();
    let buttons = narrow.actions.unwrap();
    assert!(buttons[2].y > buttons[0].y, "status wraps below the action buttons");
    assert!(buttons.iter().all(|rect| rect.bottom() <= narrow.viewport.y
        && rect.x >= narrow.action_host.x
        && rect.right() <= narrow.action_host.right()));
    input
        .send(RawInputEvent::PointerWheel {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            device: PointerDevice::Mouse,
            delta: WheelDelta::Pixels(0.0, -300.0),
            position: Point::new(narrow.viewport.x + 8.0, narrow.viewport.y + 10.0),
        })
        .unwrap();
    let scrolled = wait_form("scrolled fields and hittable actions", &|form| {
        form.scroll > 10.0 && form.action_hits
    });
    assert_eq!(scrolled.form.as_ref().unwrap().actions, Some(buttons));
    click(center(buttons[0]));
    let applied = wait_form("applied completed draft", &|form| {
        form.committed == pending_form.draft && form.actions.is_none()
    });
    assert_eq!(applied.form.as_ref().unwrap().action_host.height, 0.0);

    println!(
        "TODO inspector viewports {:?} and {:?}; field scroll {}; fixed action and indicator rects {:?}",
        pending_form.viewport,
        narrow.viewport,
        scrolled.form.as_ref().unwrap().scroll,
        buttons
    );
    drop(input);
    worker.join().unwrap();
}
