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
