use super::super::app::todo_theme;
use super::super::model::{DateFilter, Edit, Planner, SortField, StatusFilter, TaskId};
use super::super::views::inspector::TaskForm;
use super::super::views::projects::{mount_projects, scope_for_node};
use super::super::views::tasks::{TaskSource, mount_task_list, sort_field, sort_key};
use super::super::views::{mounted_mut, set_label};
use super::overlays::{
    APPLY, CANCEL, DELETE, NEW_TASK, SET_COMPLETED, TASK_ACTIONS, MenuCommand, NewTask,
    PlannerMenu, TaskActionSubject, TaskCommand, TaskContextMenu, TaskTargets, confirm_delete,
};
use super::tour::{TodoTour, TourAction, TourControls, TourHint};
use chrono::Local;
use halcyon::core::app::{Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams, Justification};
use halcyon::core::math::Point;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::engines::cell_source::Severity;
use halcyon::model::dialog::DialogHandle;
use halcyon::prelude::{Button, Flex, Label, TextField};
use halcyon::runtime::actions::{
    ActionClaim, ActionContinuation, ActionDefinition, ActionExposure, ActionFacts, ActionId,
    ActionOutcome, ActionProviderId, ActionRefusal, ActionRequest, ActionSubject, ActionTarget,
};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::dropdown_menu::DropdownMenu;
use halcyon::widgets::flex_spacer::FlexSpacer;
use halcyon::widgets::list_view::{ListView, RowId};
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::readout::LabelValueReadout;
use halcyon::widgets::segmented_control::{Segment, SegmentedControl};
use halcyon::widgets::split_pane::{
    SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy,
};
use halcyon::widgets::tabular_view::data_adapter::{OrderRevision, SortOperation};
use halcyon::widgets::tabular_view::intents::SortDirection;
use halcyon::widgets::tooltip_host::TooltipHost;
use halcyon::widgets::tree_view::TreeView;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const VISIBLE_DIVIDER: SplitPaneInteractionPolicy = SplitPaneInteractionPolicy {
    divider_visibility: SplitPaneDividerVisibility::OnInteraction,
};

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "inspector_tests.rs"]
mod inspector_tests;

#[cfg(test)]
mod context_tests {
    use super::*;
    use halcyon::core::app::{AppContext, ModalStack, NavCommand, ScreenStack};
    use halcyon::core::event::{
        Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode,
    };
    use halcyon::core::widget::EventContext;

    fn accept_delete_confirmation(cx: &mut ScreenContext<'_>) {
        let mut queued = cx.app.take_nav_queue();
        assert_eq!(queued.len(), 1);
        let NavCommand::OpenModal(mut dialog) = queued.remove(0) else {
            panic!("expected the task delete confirmation");
        };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        {
            let mut frame = ScreenFrameContext {
                app: cx.app,
                tree: &mut tree,
                parent_node: root,
            };
            let _ = dialog.build(&mut frame);
        }
        let children = tree.children(root);
        let [body] = children.as_slice() else {
            panic!("expected the mounted dialog body");
        };
        let owner = tree.widget_id_for_node(*body).unwrap();
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut event_cx = EventContext::new(
            owner, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false,
            KeyboardAuthorityMode::Navigation,
        );
        for key_code in [KeyCode::Right, KeyCode::Enter] {
            let event = Event::Key(KeyEvent {
                key_code,
                physical_key: PhysicalKeyCode::Unknown,
                is_down: true,
                is_repeat: false,
                modifiers: Modifiers::default(),
                text: None,
            });
            assert!(tree.node_mut(*body).unwrap().widget_mut()
                .handle_event(&mut event_cx, &event, EventPhase::Target));
        }
        dialog.flush_pending_actions(cx);
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::CloseModal]));
    }

    #[test]
    fn task_context_keeps_filtered_members_and_refuses_a_missing_member() {
        let mut todo = TodoScreen::new();
        let (hidden, anchor) = (TaskId(1), TaskId(9));
        {
            let mut model = todo.model.borrow_mut();
            let title = model.task(anchor).unwrap().title.clone();
            model.filter(|filters| filters.query = title);
            assert!(model.contains_visible(anchor));
            assert!(!model.contains_visible(hidden));
            assert!(!model.task(hidden).unwrap().completed);
        }
        let ids = [hidden, anchor];
        let targets = TaskTargets::Context(Rc::from(ids));
        let mut app = AppContext::new(todo_theme(false));
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);

        let subject = {
            let planner = todo.model.borrow();
            TaskActionSubject::captured(&ids.map(|id| planner.task(id).unwrap()))
        };
        assert!(subject.admitted(&todo.model.borrow(), None));
        todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true), targets.clone());
        assert!(todo.model.borrow().task(hidden).unwrap().completed);
        assert!(!subject.admitted(&todo.model.borrow(), None));

        todo.settle_task_command(&mut cx, TaskCommand::Delete, targets.clone());
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::OpenModal(_)]));
        assert_eq!(todo.delete.as_ref().unwrap().targets.ids(), &ids);

        assert!(todo.model.borrow_mut().delete(hidden));
        let count = todo.model.borrow().counts().total;
        todo.settle_task_command(&mut cx, TaskCommand::Duplicate, targets);
        assert_eq!(todo.model.borrow().counts().total, count);
        assert!(todo.model.borrow().task(anchor).is_some());
        assert!(cx.app.take_nav_queue().is_empty());
    }

    #[test]
    fn confirmed_context_delete_revalidates_the_entire_filtered_target_set() {
        for remove_member in [false, true] {
            let mut todo = TodoScreen::new();
            let ids = [TaskId(1), TaskId(9)];
            {
                let mut model = todo.model.borrow_mut();
                let title = model.task(ids[1]).unwrap().title.clone();
                model.filter(|filters| filters.query = title);
                assert!(!model.contains_visible(ids[0]));
                assert!(model.contains_visible(ids[1]));
            }
            let mut app = AppContext::new(todo_theme(false));
            let mut screens = ScreenStack::new();
            let mut modals = ModalStack::new();
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            let targets = TaskTargets::Context(Rc::from(ids));
            todo.settle_task_command(&mut cx, TaskCommand::Delete, targets);
            assert_eq!(todo.delete.as_ref().unwrap().targets.ids(), &ids);
            if remove_member {
                assert!(todo.model.borrow_mut().delete(ids[0]));
            }
            let before = todo.model.borrow().counts().total;
            accept_delete_confirmation(&mut cx);
            assert_eq!(todo.delete.as_ref().unwrap().dialog.pressed_key().as_deref(), Some("delete"));
            todo.settle_delete(&mut cx);
            assert!(todo.delete.is_none());
            let model = todo.model.borrow();
            assert!(model.task(ids[0]).is_none());
            assert_eq!(model.task(ids[1]).is_some(), remove_member);
            assert_eq!(model.counts().total, if remove_member { before } else { before - 2 });
            assert_eq!(todo.status.is_empty(), remove_member);
        }
    }

    #[test]
    fn inspected_task_drafts_and_command_scopes_survive_focus_and_retirement() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        {
            let mut frame = ScreenFrameContext { app: &mut app, tree: &mut tree, parent_node: root };
            let _ = todo.build(&mut frame);
        }
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let (inspected, focused) = (TaskId(1), TaskId(9));
        todo.settle(&mut cx, Intent::Select(inspected));
        todo.update(&mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        todo.update(&mut tree);
        let form = todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root;
        {
            let mut model = todo.model.borrow_mut();
            assert!(model.edit(inspected, Edit::Estimate(17)));
            assert!(model.edit(focused, Edit::Completed(false)));
            assert!(model.edit(focused, Edit::Estimate(23)));
        }
        todo.settle(&mut cx, Intent::Select(focused));
        todo.update(&mut tree);
        assert_eq!(todo.inspected, Some(inspected));
        assert_eq!(todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root, form);
        let focused_draft = todo.model.borrow().draft(focused).unwrap().clone();
        todo.settle(&mut cx, Intent::Cancel(inspected));
        assert!(!todo.model.borrow().has_draft(inspected));
        assert_eq!(todo.model.borrow().draft(focused), Some(&focused_draft));
        assert!(todo.model.borrow_mut().edit(inspected, Edit::Estimate(19)));
        todo.settle(&mut cx, Intent::Apply(inspected));
        assert_eq!(todo.model.borrow().task(inspected).unwrap().estimate, 19);
        assert_eq!(todo.model.borrow().draft(focused), Some(&focused_draft));
        let before = todo.model.borrow().counts().total;
        todo.settle_task_command(&mut cx, TaskCommand::Duplicate, TaskTargets::Focused(focused));
        assert_eq!(todo.model.borrow().counts().total, before + 1);
        assert_eq!(todo.inspected, Some(inspected));
        let targets = TaskTargets::Context(Rc::from([inspected, focused]));
        todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true), targets);
        assert!([inspected, focused].into_iter().all(|id| todo.model.borrow().task(id).unwrap().completed));
        assert!(todo.model.borrow_mut().edit(inspected, Edit::Completed(false)));
        let draft = todo.model.borrow().draft(inspected).unwrap().clone();
        let title = todo.model.borrow().task(focused).unwrap().title.clone();
        let search = todo.mounted.as_ref().unwrap().search;
        mounted_mut::<TextField>(&mut tree, search).set_text(&title);
        todo.update(&mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));
        mounted_mut::<TextField>(&mut tree, search).set_text("");
        todo.update(&mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        todo.update(&mut tree);
        todo.settle(&mut cx, Intent::ClearCurrent);
        todo.update(&mut tree);
        assert!(todo.inspected.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));
        todo.settle(&mut cx, Intent::Select(inspected));
        todo.update(&mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        todo.settle(&mut cx, Intent::Inspect(inspected));
        todo.update(&mut tree);
        assert!(todo.model.borrow_mut().delete(inspected));
        todo.update(&mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
    }
}

enum Intent {
    Status(StatusFilter),
    Date(DateFilter),
    Select(TaskId),
    Inspect(TaskId),
    ClearCurrent,
    Theme(bool),
    NewTask,
    Created(bool),
    RowCompleted(bool),
    InspectorCompleted(TaskId, bool),
    Apply(TaskId),
    Cancel(TaskId),
    RowContext(TaskId, Point, Vec<TaskId>),
    TourStart,
    TourNext,
    TourEnd,
}

struct TourMount {
    viewport: NodeId,
    hint: NodeId,
    buttons: NodeId,
    primary: NodeId,
    end: Option<NodeId>,
    controls: TourControls,
}

struct Mounted {
    actions: NodeId,
    search: NodeId,
    counts: [NodeId; 4],
    sort: NodeId,
    theme: NodeId,
    new_task: NodeId,
    tour: TourMount,
    projects: NodeId,
    project_focus: Option<u64>,
    task_region: NodeId,
    task_pane: NodeId,
    task_split_ratio: Rc<Cell<f32>>,
    tasks: NodeId,
    task_body: NodeId,
    order_input: u64,
    order_revision: Option<OrderRevision>,
    inspector: Option<TaskForm>,
    new_inspector_commands: Option<[NodeId; 2]>,
    selection_available: bool,
    progress: NodeId,
    completion: NodeId,
    matches: NodeId,
    status: NodeId,
}

impl Mounted {
    fn confirmed_sort(&self, tree: &mut WidgetTree) -> (SortField, SortDirection) {
        mounted_mut::<ListView<TaskSource>>(tree, self.tasks)
            .applied_sort()
            .and_then(|snapshot| {
                let term = snapshot.spec.terms.first()?;
                Some((sort_field(&term.key)?, term.direction))
            })
            .unwrap_or((SortField::Due, SortDirection::Ascending))
    }

    fn request_sort(&self, tree: &mut WidgetTree, field: SortField, direction: SortDirection) {
        let _ = mounted_mut::<ListView<TaskSource>>(tree, self.tasks).request_sort(
            SortOperation::SetDirection {
                key: sort_key(field),
                direction,
                additive: false,
            },
        );
    }

    fn project_inspector(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        current: Option<TaskId>,
        intents: &Rc<RefCell<Vec<Intent>>>,
    ) {
        let Some(id) = current else {
            if let Some(inspector) = self.inspector.take() {
                tree.replace_widget_only(self.task_region, Box::new(Flex::column()));
                tree.remove_node(inspector.root);
            }
            return;
        };

        // Change the layout owner around the task list. The list and its
        // scrolling and selection owners keep their original nodes.
        let inspector = self.inspector.get_or_insert_with(|| {
            let completion_intents = Rc::clone(intents);
            let inspector = TaskForm::mount(tree, self.task_region, model, id, move |id, value| {
                completion_intents.borrow_mut().push(Intent::InspectorCompleted(id, value));
            });
            let ratio = Rc::clone(&self.task_split_ratio);
            let split = SplitPane::horizontal(self.task_pane, inspector.root)
                .with_compact_gutter(true)
                .initial_ratio(ratio.get())
                .leading_min(410.0)
                .trailing_min(300.0)
                .with_interaction_policy(VISIBLE_DIVIDER)
                .on_ratio_changed(move |value| ratio.set(value));
            tree.replace_widget_only(self.task_region, Box::new(split));
            inspector
        });
        inspector.project(tree, model, id);
        if let Some(nodes) = inspector.project_actions(tree, model.borrow().has_draft(id), || {
            [Button::with_text("Apply"), Button::with_text("Cancel")]
        }) {
            self.new_inspector_commands = Some(nodes);
        }
    }

    fn project(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        status: &str,
        intents: &Rc<RefCell<Vec<Intent>>>,
        inspected: &mut Option<TaskId>,
    ) -> bool {
        let mut project_changed = false;
        let project_key = mounted_mut::<TreeView>(tree, self.projects)
            .selection_state()
            .focus_key;
        if self.project_focus != project_key {
            self.project_focus = project_key;
            if let Some(scope) = project_key.and_then(scope_for_node) {
                let mut planner = model.borrow_mut();
                project_changed = planner.filters().project != scope;
                planner.filter(|filters| filters.project = scope);
            }
        }

        let mut planner = model.borrow_mut();
        if planner.current().is_none()
            && let Some(row) = mounted_mut::<ListView<TaskSource>>(tree, self.tasks).focused_row()
        {
            // A filter can clear current while the list keeps its focus. Select only admits visible tasks.
            planner.select(TaskId(row.raw()));
        }
        let selection_available = planner.current().is_some();
        if self.selection_available != selection_available {
            self.selection_available = selection_available;
            tree.request_widget_enabled(self.actions, selection_available)
                .expect("mounted DropdownMenu supports ordinary availability");
        }
        let version = planner.order_input_revision();
        let counts = planner.counts();
        let matching = planner.matching_count();
        drop(planner);

        if self.order_input != version {
            self.order_input = version;
            mounted_mut::<ListView<TaskSource>>(tree, self.tasks).refresh_visible_cells();
            tree.mark_paint_dirty(self.task_body);
        }
        let revision = mounted_mut::<ListView<TaskSource>>(tree, self.tasks)
            .applied_sort()
            .map(|snapshot| snapshot.order_revision);
        if self.order_revision != revision {
            self.order_revision = revision;
            tree.mark_layout_dirty(self.task_body);
        }

        if inspected.is_some_and(|id| !model.borrow().contains_visible(id)) {
            *inspected = None;
        }
        self.project_inspector(tree, model, *inspected, intents);
        for (node, value) in self.counts.into_iter().zip([
            counts.total,
            counts.today,
            counts.overdue,
            counts.completed,
        ]) {
            let value = value.to_string();
            let readout = mounted_mut::<LabelValueReadout>(tree, node);
            if readout.value() != value {
                readout.set_value(value);
                tree.mark_layout_dirty(node);
            }
        }
        let progress = mounted_mut::<ProgressBar>(tree, self.progress);
        let fraction = counts.progress();
        if progress.value() != fraction {
            progress.set_value(fraction);
            tree.mark_paint_dirty(self.progress);
        }
        set_label(
            tree,
            self.completion,
            format!(
                "{}/{} completed · {:.0}%",
                counts.completed,
                counts.total,
                fraction * 100.0,
            ),
        );
        set_label(
            tree,
            self.matches,
            if matching == 1 {
                "1 matching task".into()
            } else {
                format!("{matching} matching tasks")
            },
        );
        let selected = mounted_mut::<ListView<TaskSource>>(tree, self.tasks).selection_count();
        let mut selection = if selected == 1 {
            "1 task selected".into()
        } else {
            format!("{selected} tasks selected")
        };
        if !status.is_empty() {
            selection.push_str(" · ");
            selection.push_str(status);
        } else if matching == 0 {
            selection.push_str(" · No tasks match");
        }
        set_label(tree, self.status, selection);
        project_changed
    }
}

struct PendingDelete {
    targets: TaskTargets,
    dialog: DialogHandle,
    continuation: Option<ActionContinuation>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CommandFacts {
    current: Option<TaskId>,
    inspected: Option<TaskId>,
    order_revision: u64,
    editor_revision: u64,
    delete_pending: bool,
}

pub struct TodoScreen {
    placeholder: Label,
    model: Rc<RefCell<Planner>>,
    inspected: Option<TaskId>,
    intents: Rc<RefCell<Vec<Intent>>>,
    mounted: Option<Mounted>,
    status: String,
    actions_menu: PlannerMenu,
    sort_menu: PlannerMenu,
    theme_menu: PlannerMenu,
    task_context: Option<TaskContextMenu>,
    tour: TodoTour,
    delete: Option<PendingDelete>,
    dark: bool,
    rebuild: bool,
    action_provider: Option<ActionProviderId>,
    published_commands: Option<CommandFacts>,
}

impl TodoScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            model: Rc::new(RefCell::new(Planner::new(Local::now().date_naive()))),
            inspected: None,
            intents: Rc::new(RefCell::new(Vec::new())),
            mounted: None,
            status: String::new(),
            actions_menu: PlannerMenu::new(),
            sort_menu: PlannerMenu::new(),
            theme_menu: PlannerMenu::new(),
            task_context: None,
            tour: TodoTour::new(),
            delete: None,
            dark: false,
            rebuild: true,
            action_provider: None,
            published_commands: None,
        }
    }

    fn notify(&mut self, cx: &mut ScreenContext<'_>, message: impl Into<String>) {
        self.status = message.into();
        cx.push_toast(self.status.clone(), 4200, None);
    }

    fn capture_edits(&mut self, tree: &mut WidgetTree) {
        let Some(mount) = &self.mounted else { return };
        let mut model = self.model.borrow_mut();
        if let Some(inspector) = &mount.inspector {
            inspector.capture_edits(tree, &mut model);
        }
        let text = mounted_mut::<TextField>(tree, mount.search).text();
        if model.filters().query != text {
            model.filter(|filters| filters.query = text.into());
            self.status.clear();
            self.tour.signal(TourAction::FilterOrSort);
        }
    }

    fn settle_menu(&mut self, cx: &mut ScreenContext<'_>) {
        // Sorting remains a view configuration transaction.
        if let Some(command) = self.sort_menu.result() {
            self.settle_command(cx, command);
        }
        if let Some(command) = self.theme_menu.result() {
            self.settle_command(cx, command);
        }
    }

    fn settle_command(&mut self, cx: &mut ScreenContext<'_>, command: MenuCommand) {
        match command {
            MenuCommand::Tasks(command, targets) => { self.settle_task_command(cx, command, targets); }
            MenuCommand::Sort(field, direction) => {
                if let (Some(mount), Some(tree)) = (&self.mounted, cx.tree.as_deref_mut()) {
                    mount.request_sort(tree, field, direction);
                }
            }
            MenuCommand::Theme(dark) => self.settle(cx, Intent::Theme(dark)),
        }
    }

    fn settle_task_command(&mut self, cx: &mut ScreenContext<'_>, command: TaskCommand, targets: TaskTargets) -> ActionOutcome {
        let mut model = self.model.borrow_mut();
        if targets.ids().is_empty() || !targets.admitted(&model) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let ids = targets.ids();
        let count = ids.len();
        match command {
            TaskCommand::Duplicate => {
                for &id in ids {
                    model.duplicate(id);
                }
                drop(model);
                let message = if count == 1 { "Task duplicated.".into() } else { format!("{count} tasks duplicated.") };
                self.notify(cx, message);
            }
            TaskCommand::SetCompleted(value) => {
                for &id in ids {
                    model.complete(id, value);
                }
                drop(model);
                let message = match (count, value) {
                    (1, true) => "Task marked completed.".into(),
                    (1, false) => "Task reopened.".into(),
                    (_, true) => format!("{count} tasks marked completed."),
                    (_, false) => format!("{count} tasks reopened."),
                };
                self.notify(cx, message);
            }
            TaskCommand::Delete => {
                if self.delete.is_some() {
                    return ActionOutcome::Rejected(ActionRefusal::Disabled(None));
                }
                let label = if let [id] = ids {
                    format!("“{}”", model.task(*id).expect("admitted menu target").title)
                } else {
                    format!("{count} selected tasks")
                };
                drop(model);
                self.tour.obscured = true;
                let dialog = confirm_delete(cx, label, count > 1);
                let continuation = cx.defer_current_action();
                self.delete = Some(PendingDelete { targets, dialog, continuation });
                if let Some(token) = continuation {
                    return ActionOutcome::Deferred(token);
                }
            }
        }
        ActionOutcome::Handled
    }

    fn open_task_context(&mut self, cx: &mut ScreenContext<'_>, id: TaskId, point: Point, targets: Vec<TaskId>) {
        if self.task_context.is_some() || !cx.modals.is_empty() || !targets.contains(&id) {
            return;
        }
        let model = self.model.borrow();
        let tasks: Option<Vec<_>> = targets.iter().map(|&id| model.task(id)).collect();
        if let Some(tasks) = tasks {
            self.tour.obscured = true;
            self.task_context = TaskContextMenu::open(cx, id, point, &tasks);
        }
    }

    fn project_context_row(&self, tree: &mut WidgetTree) {
        let Some(mount) = &self.mounted else { return };
        let context_row = self.task_context.as_ref().and_then(TaskContextMenu::open_target)
            .map(|task| RowId::from_raw(task.0));
        if mounted_mut::<ListView<TaskSource>>(tree, mount.tasks).set_context_row(context_row) {
            tree.mark_paint_dirty(mount.task_body);
        }
    }

    fn retire_stale_context(&mut self, cx: &mut ScreenContext<'_>) {
        if self.task_context.as_ref().is_some_and(|menu| !menu.is_current(&self.model.borrow())) {
            let menu = self.task_context.take().unwrap();
            // A consumed selection already asked the existing modal to close.
            if menu.is_open() {
                menu.dismiss();
                cx.nav_close_modal();
            }
        }
    }

    fn settle_task_context(&mut self, cx: &mut ScreenContext<'_>) {
        self.retire_stale_context(cx);
        let Some(menu) = &self.task_context else { return };
        if !menu.is_open() {
            self.task_context = None;
        }
    }

    fn settle_delete(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(pending) = &self.delete else {
            return;
        };
        if pending.dialog.is_open() {
            return;
        }
        let pending = self.delete.take().unwrap();
        let accepted = pending.dialog.pressed_key().as_deref() == Some("delete");
        if let Some(token) = pending.continuation {
            cx.settle_action_confirmation(token, accepted);
            return;
        }
        if accepted {
            self.delete_tasks(cx, pending.targets);
        }
    }

    fn delete_tasks(&mut self, cx: &mut ScreenContext<'_>, targets: TaskTargets) -> ActionOutcome {
        let mut model = self.model.borrow_mut();
        if targets.ids().is_empty() || !targets.admitted(&model) {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let ids = targets.ids();
        for &id in ids {
            model.delete(id);
        }
        drop(model);
        let message = if ids.len() == 1 { "Task deleted.".into() } else { format!("{} tasks deleted.", ids.len()) };
        self.notify(cx, message);
        ActionOutcome::Handled
    }

    fn settle(&mut self, cx: &mut ScreenContext<'_>, intent: Intent) {
        match intent {
            Intent::Status(status) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().status != status {
                    model.filter(|filters| filters.status = status);
                    self.tour.signal(TourAction::FilterOrSort);
                }
            }
            Intent::Date(date) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().date != date {
                    model.filter(|filters| filters.date = date);
                    self.tour.signal(TourAction::FilterOrSort);
                }
            }
            Intent::Select(id) => {
                let mut planner = self.model.borrow_mut();
                let previous = planner.current();
                planner.select(id);
                if planner.current() != previous {
                    self.status.clear();
                }
            }
            Intent::ClearCurrent => {
                self.inspected = None;
                if self.model.borrow_mut().clear_current() {
                    self.status.clear();
                }
            }
            Intent::Inspect(id) => {
                if self.model.borrow().contains_visible(id) {
                    self.inspected = Some(id);
                }
            }
            Intent::Theme(dark) => {
                self.dark = dark;
                let theme = todo_theme(dark);
                cx.app.set_theme(theme);
            }
            Intent::NewTask => {
                self.tour.obscured = true;
                let intents = Rc::clone(&self.intents);
                cx.nav_open_modal(Box::new(NewTask::new(
                    Rc::clone(&self.model),
                    move |visible| {
                        intents.borrow_mut().push(Intent::Created(visible));
                    },
                )));
            }
            Intent::Created(visible) => {
                self.notify(cx, if visible { "Task created." } else { "Task created. Current filters hide it." });
                self.tour.signal(TourAction::Created);
            }
            Intent::RowCompleted(value) => {
                self.status = if value {
                    "Task marked completed."
                } else {
                    "Task reopened."
                }
                .into();
                self.tour.signal(TourAction::Completed);
            }
            Intent::InspectorCompleted(id, value) => {
                self.model.borrow_mut().edit(id, Edit::Completed(value));
            }
            Intent::Apply(id) => {
                let completion_changed = {
                    let model = self.model.borrow();
                    model.task(id).zip(model.draft(id)).is_some_and(|(task, draft)| task.completed != draft.completed)
                };
                let result = self.model.borrow_mut().apply(id);
                match result {
                    Ok(true) => {
                        let message = if self.model.borrow().contains_visible(id) {
                            "Changes applied in memory."
                        } else {
                            "Changes applied. Current filters hide the task."
                        };
                        self.notify(cx, message);
                        if !self.tour.signal(TourAction::Edited) && completion_changed {
                            self.tour.signal(TourAction::Completed);
                        }
                    }
                    Ok(false) => {}
                    Err(error) => self.notify(cx, error),
                }
            }
            Intent::Cancel(id) => {
                if self.model.borrow_mut().cancel(id) {
                    self.status = "Unapplied edits discarded.".into();
                    self.tour.signal(TourAction::Edited);
                }
            }
            Intent::RowContext(id, point, targets) => self.open_task_context(cx, id, point, targets),
            Intent::TourStart => self.tour.start(),
            Intent::TourNext => self.tour.next(),
            Intent::TourEnd => self.tour.end(),
        }
    }

    fn project_menus(&mut self, tree: &mut WidgetTree, app: Option<&mut halcyon::core::app::AppContext>) {
        let Some(mount) = &self.mounted else {
            return;
        };
        let multiple =
            mounted_mut::<ListView<TaskSource>>(tree, mount.tasks).selection_count() > 1;
        let items = (self.action_provider.is_some() && app.is_some()).then(|| {
            let planner = self.model.borrow();
            self.actions_menu
                .prepare_task(planner.current().and_then(|id| planner.task(id)), multiple)
        }).flatten();
        if let Some(items) = items {
            let bindings = self.actions_menu.action_bindings(self.action_provider.as_ref().unwrap());
            app.unwrap().set_action_dropdown_bindings(tree, mount.actions, items, bindings)
                .expect("unique task command leaves");
        }
        let (field, direction) = mount.confirmed_sort(tree);
        if let Some(items) = self.sort_menu.prepare_sort(field, direction) {
            mounted_mut::<DropdownMenu>(tree, mount.sort).set_actions(items);
            tree.mark_paint_dirty(mount.sort);
            self.tour.signal(TourAction::FilterOrSort);
        }
        if let Some(items) = self.theme_menu.prepare_theme(self.dark) {
            mounted_mut::<DropdownMenu>(tree, mount.theme).set_actions(items);
            tree.mark_paint_dirty(mount.theme);
        }
    }

    fn publish_command_facts(&mut self, cx: &mut ScreenContext<'_>) {
        let facts = {
            let planner = self.model.borrow();
            CommandFacts { current: planner.current(), inspected: self.inspected,
                order_revision: planner.order_input_revision(), editor_revision: planner.editor_revision(),
                delete_pending: self.delete.is_some() }
        };
        if self.published_commands.replace(facts) != Some(facts) {
            cx.invalidate_actions();
        }
    }

    fn project_settled_inspector(&mut self, cx: &mut ScreenContext<'_>) {
        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut()) {
            mount.project_inspector(tree, &self.model, self.inspected, &self.intents);
        }
    }

    fn project_tour(&mut self, tree: &mut WidgetTree) {
        let Some(mount) = &mut self.mounted else { return };
        let guide = &mut mount.tour;
        let controls = self.tour.controls();
        if guide.controls != controls {
            tree.replace_widget_only(guide.primary, Box::new(tour_primary(controls, &self.intents)));
            let tip = tree.parent(guide.primary).expect("mounted tour TooltipHost");
            mounted_mut::<TooltipHost>(tree, tip).set_text(match controls {
                TourControls::Start => "Quick tour",
                TourControls::Next => "Next tour step",
                TourControls::Finish => "Finish tour",
            });
            tree.set_flex(tip, if controls == TourControls::Start {
                FlexParams::fixed(28.0)
            } else {
                FlexParams::new(0.0, 0.0, 0.0)
            });
            tree.mark_paint_dirty(tip);
            if controls == TourControls::Start {
                if let Some(end) = guide.end.take() {
                    tree.remove_node(end);
                }
            } else if guide.end.is_none() {
                guide.end = Some(tree.add_child(guide.buttons,
                    Box::new(button("End tour", true, &self.intents, || Intent::TourEnd).with_padding(5.0)), None, 0));
            }
            guide.controls = controls;
        }
        self.tour.place(tree, guide.hint, guide.viewport, [
            mount.projects, mount.search, mount.new_task,
            mount.inspector.as_ref().map_or(mount.tasks, |inspector| inspector.root),
            mount.tasks, mount.tasks,
        ]);
    }
}

fn button(
    label: &str,
    enabled: bool,
    intents: &Rc<RefCell<Vec<Intent>>>,
    next: impl Fn() -> Intent + 'static,
) -> Button {
    let intents = Rc::clone(intents);
    Button::with_text(label)
        .with_enabled(enabled)
        .on_click(move || {
            intents.borrow_mut().push(next());
        })
}

fn segments(
    labels: &[&str],
    selected: usize,
    intents: &Rc<RefCell<Vec<Intent>>>,
    next: impl Fn(usize) -> Intent + 'static,
) -> SegmentedControl {
    let intents = Rc::clone(intents);
    SegmentedControl::new(labels.iter().copied().map(Segment::new).collect(), selected)
        .with_equal_width(false)
        .on_change(move |index| intents.borrow_mut().push(next(index)))
}

fn tour_primary(controls: TourControls, intents: &Rc<RefCell<Vec<Intent>>>) -> Button {
    let (label, intent): (_, fn() -> Intent) = match controls {
        TourControls::Start => ("?", || Intent::TourStart),
        TourControls::Next => ("Next", || Intent::TourNext),
        TourControls::Finish => ("Finish", || Intent::TourNext),
    };
    button(label, true, intents, intent).with_padding(5.0)
}

impl Screen for TodoScreen {
    fn action_definitions(&self) -> &[ActionDefinition] { &TASK_ACTIONS }

    fn default_action_request(&self, id: ActionId) -> Option<ActionRequest> {
        if id == SET_COMPLETED.id() {
            let planner = self.model.borrow();
            let task = planner.task(planner.current()?)?;
            return Some(SET_COMPLETED.request(!task.completed));
        }
        TASK_ACTIONS.iter().find(|definition| definition.id == id)?.unit_request()
    }

    fn evaluate_action(&self, request: &ActionRequest, exact: Option<&ActionSubject>) -> ActionClaim {
        if NEW_TASK.arguments(request).is_some() {
            return if exact.is_none_or(|subject| *subject == ActionSubject::unit()) {
                ActionClaim::present(ActionSubject::unit(), ActionFacts::enabled())
            } else {
                ActionClaim::Rejected(ActionRefusal::InvalidRequest)
            };
        }
        let inspector = APPLY.arguments(request).is_some() || CANCEL.arguments(request).is_some();
        let command = TaskCommand::from_request(request);
        if !inspector && command.is_none() {
            return ActionClaim::Absent;
        }
        let planner = self.model.borrow();
        let subject = if let Some(subject) = exact {
            let Some(target) = subject.value::<TaskActionSubject>() else {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            };
            if inspector != matches!(target, TaskActionSubject::Inspected(_)) {
                return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
            }
            subject.clone()
        } else {
            let selected = if inspector {
                self.inspected.map(TaskActionSubject::Inspected)
            } else {
                planner.current().map(TaskActionSubject::Focused)
            };
            let Some(target) = selected else {
                return ActionClaim::present(ActionSubject::unit(), ActionFacts::disabled(None));
            };
            ActionSubject::new(target)
        };
        let target = subject.value::<TaskActionSubject>().unwrap();
        if !target.admitted(&planner, self.inspected) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let mut facts = if matches!(target, TaskActionSubject::Inspected(id) if !planner.has_draft(*id))
            || matches!(command, Some(TaskCommand::Delete)) && self.delete.is_some()
        {
            ActionFacts::disabled(None)
        } else {
            ActionFacts::enabled()
        };
        if matches!(command, Some(TaskCommand::SetCompleted(false))) {
            facts = facts.with_label("Reopen");
        }
        ActionClaim::present(subject, facts)
    }

    fn execute_action(
        &mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject,
    ) -> ActionOutcome {
        let outcome = if NEW_TASK.arguments(request).is_some() {
            self.settle(cx, Intent::NewTask);
            ActionOutcome::Handled
        } else if let Some(target) = subject.value::<TaskActionSubject>() {
            match target {
                TaskActionSubject::Inspected(id) => {
                    if APPLY.arguments(request).is_some() {
                        self.settle(cx, Intent::Apply(*id));
                        if self.model.borrow().has_draft(*id) {
                            ActionOutcome::Rejected(ActionRefusal::InvalidRequest)
                        } else {
                            self.project_settled_inspector(cx);
                            ActionOutcome::Handled
                        }
                    } else if CANCEL.arguments(request).is_some() {
                        self.settle(cx, Intent::Cancel(*id));
                        self.project_settled_inspector(cx);
                        ActionOutcome::Handled
                    } else { ActionOutcome::Rejected(ActionRefusal::InvalidRequest) }
                }
                _ => match (TaskCommand::from_request(request), target.targets()) {
                    (Some(command), Some(targets)) => self.settle_task_command(cx, command, targets),
                    _ => ActionOutcome::Rejected(ActionRefusal::InvalidRequest),
                },
            }
        } else { ActionOutcome::Rejected(ActionRefusal::InvalidRequest) };
        self.publish_command_facts(cx);
        outcome
    }

    fn complete_action(
        &mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject,
    ) -> ActionOutcome {
        if DELETE.arguments(request).is_none() {
            return ActionOutcome::Rejected(ActionRefusal::InvalidRequest);
        }
        let Some(targets) = subject.value::<TaskActionSubject>().and_then(TaskActionSubject::targets) else {
            return ActionOutcome::Rejected(ActionRefusal::ObsoleteLifetime);
        };
        let outcome = self.delete_tasks(cx, targets);
        self.publish_command_facts(cx);
        outcome
    }

    fn evaluate_action_confirmation(&self, request: &ActionRequest, subject: &ActionSubject) -> ActionClaim {
        if DELETE.arguments(request).is_none() {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        let Some(targets) = subject.value::<TaskActionSubject>().and_then(TaskActionSubject::targets) else {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        };
        if targets.ids().is_empty() || !targets.admitted(&self.model.borrow()) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        ActionClaim::present(subject.clone(), ActionFacts::enabled())
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }
        let root = cx.mount_child(Box::new(Flex::column()));
        let padding = cx.app.theme.padding.m;
        let tree = &mut *cx.tree;
        let toolbar = halcyon::widgets::Toolbar::new()
            .with_overflow(halcyon::widgets::ToolbarOverflow::Wrap)
            .with_group_spacing(4.0)
            .mount(tree, root);
        tree.set_flex(toolbar.toolbar, FlexParams::new(0.0, 0.0, 0.0));
        let toolbar = toolbar.content;
        let search = TextField::new()
            .with_placeholder("Search tasks")
            .with_text(self.model.borrow().filters().query.as_str());
        let search = tree.add_child(toolbar, Box::new(search), None, 0);
        tree.set_flex(search, FlexParams::fixed(180.0));
        let status = segments(&["All", "Open", "Completed"], 0, &self.intents, |i| {
            Intent::Status(StatusFilter::ALL[i])
        });
        tree.add_child(toolbar, Box::new(status), None, 0);
        let date = segments(
            &["Any date", "Today", "Upcoming", "Overdue"],
            0,
            &self.intents,
            |i| Intent::Date(DateFilter::ALL[i]),
        );
        tree.add_child(toolbar, Box::new(date), None, 0);
        let space = tree.add_child(toolbar, Box::new(FlexSpacer::new()), None, 0);
        tree.set_flex(space, FlexParams::flexible(1.0));
        let commands = tree.add_child(
            toolbar,
            Box::new(halcyon::widgets::ToolbarGroup::new().with_spacing(4.0)),
            None,
            0,
        );
        let new_task = tree.add_child(
            commands,
            Box::new(Button::with_text("New task")),
            None,
            0,
        );
        cx.app.bind_action_button(tree, new_task, ActionExposure::new(NEW_TASK.request(()), ActionTarget::contextual()))
            .expect("ordinary mounted new task Button");
        let tip = tree.add_child(
            commands,
            Box::new(TooltipHost::new("Actions for the focused task")),
            None,
            0,
        );
        let actions = tree.add_child(
            tip,
            Box::new(
                self.actions_menu
                    .trigger("Actions", self.model.borrow().current().is_none()),
            ),
            None,
            0,
        );
        cx.app.enroll_action_dropdown(tree, actions).expect("ordinary mounted task DropdownMenu");
        tree.set_flex(tip, FlexParams::fixed(80.0));
        let sort = tree.add_child(
            commands,
            Box::new(self.sort_menu.trigger("Sort", false)),
            None,
            0,
        );
        tree.set_flex(sort, FlexParams::fixed(64.0));

        let utility = tree.add_child(toolbar,
            Box::new(halcyon::widgets::ToolbarGroup::new().with_spacing(4.0)), None, 0);
        let theme = tree.add_child(utility,
            Box::new(self.theme_menu.trigger("Theme", false)), None, 0);
        tree.set_flex(theme, FlexParams::fixed(70.0));
        let tour_buttons = tree.add_child(utility, Box::new(Flex::row().with_spacing(4.0)
            .with_align_items(Alignment::Center)), None, 0);
        let tour_tip = tree.add_child(tour_buttons, Box::new(TooltipHost::new("Quick tour")), None, 0);
        tree.set_flex(tour_tip, FlexParams::fixed(28.0));
        let tour_button = tree.add_child(tour_tip,
            Box::new(tour_primary(TourControls::Start, &self.intents)), None, 0);
        let tour_hint = tree.add_child(utility, Box::new(TourHint::new(root)), None, 0);

        let split = tree.add_child(root, Box::new(Label::new("")), None, 0);
        tree.set_flex(split, FlexParams::flexible(1.0));
        let project_pane =
            tree.add_child(split, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        let projects = mount_projects(tree, project_pane);
        tree.set_flex(projects, FlexParams::flexible(1.0));

        let right = tree.add_child(split, Box::new(Flex::column()), None, 0);
        let task_pane = tree.add_child(right, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        tree.set_flex(task_pane, FlexParams::flexible(1.0));
        let focus = Rc::clone(&self.intents);
        let inspect = Rc::clone(&self.intents);
        let complete = Rc::clone(&self.intents);
        let context = Rc::clone(&self.intents);
        let (tasks, task_body) = mount_task_list(
            tree,
            task_pane,
            Rc::clone(&self.model),
            move |id| {
                focus.borrow_mut().push(match id {
                    Some(id) => Intent::Select(id),
                    None => Intent::ClearCurrent,
                })
            },
            move |id| inspect.borrow_mut().push(Intent::Inspect(id)),
            move |_, value| complete.borrow_mut().push(Intent::RowCompleted(value)),
            move |id, point, targets| context.borrow_mut().push(Intent::RowContext(id, point, targets)),
        );
        tree.set_flex(tasks, FlexParams::flexible(1.0));
        tree.replace_widget_only(
            split,
            Box::new(
                SplitPane::horizontal(project_pane, right)
                    .with_compact_gutter(true)
                    .initial_ratio(0.181)
                    .leading_min(188.0)
                    .trailing_min(718.0)
                    .with_interaction_policy(VISIBLE_DIVIDER),
            ),
        );

        let footer_band = tree.add_child(root, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        tree.add_child(footer_band, Box::new(Divider::horizontal()), None, 0);
        let footer = tree.add_child(
            footer_band,
            Box::new(
                Flex::row()
                    .with_align_items(Alignment::Center)
                    .with_wrap()
                    .with_padding(EdgeInsets::new(4.0, padding, 4.0, padding))
                    .with_justify_content(Justification::End)
                    .with_spacing(8.0),
            ),
            None,
            0,
        );
        let leading = tree.add_child(footer, Box::new(Flex::row()
            .with_spacing(12.0).with_align_items(Alignment::Center)), None, 0);
        let completion_group = tree.add_child(
            leading,
            Box::new(
                Flex::row()
                    .with_spacing(12.0)
                    .with_align_items(Alignment::Center),
            ),
            None,
            0,
        );
        tree.set_flex(completion_group, FlexParams::fixed(320.0));
        let progress = tree.add_child(completion_group, Box::new(ProgressBar::new()), None, 0);
        tree.set_flex(progress, FlexParams::fixed(158.0));
        let completion = tree.add_child(
            completion_group,
            Box::new(Label::new("").with_size(12.0)),
            None,
            0,
        );
        let matches = tree.add_child(leading, Box::new(Label::new("").with_size(12.0)), None, 0);
        let status = tree.add_child(leading, Box::new(Label::new("").with_size(12.0)), None, 0);
        let space = tree.add_child(footer, Box::new(FlexSpacer::new()), None, 0);
        tree.set_flex(space, FlexParams::flexible(1.0));
        let stats = tree.add_child(footer, Box::new(Flex::row().with_spacing(8.0)
            .with_align_items(Alignment::Center)), None, 0);
        let counts = [
            ("Total", Severity::Neutral), ("Today", Severity::Warning),
            ("Overdue", Severity::Error), ("Completed", Severity::Success),
        ].map(|(name, severity)| tree.add_child(stats,
            Box::new(LabelValueReadout::new(name, "0").with_severity(severity)), None, 0));

        let mut mounted = Mounted {
            actions,
            search,
            counts,
            sort,
            theme,
            new_task,
            tour: TourMount { viewport: root, hint: tour_hint, buttons: tour_buttons,
                primary: tour_button, end: None, controls: TourControls::Start },
            projects,
            project_focus: None,
            task_region: right,
            task_pane,
            task_split_ratio: Rc::new(Cell::new(0.634)),
            tasks,
            task_body,
            order_input: 0,
            order_revision: None,
            inspector: None,
            new_inspector_commands: None,
            selection_available: self.model.borrow().current().is_some(),
            progress,
            completion,
            matches,
            status,
        };
        mounted.project(tree, &self.model, &self.status, &self.intents, &mut self.inspected);
        self.mounted = Some(mounted);
        self.project_menus(tree, Some(cx.app));
        self.project_tour(tree);
        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.actions_menu.dismiss();
        self.sort_menu.dismiss();
        self.theme_menu.dismiss();
        self.tour.end();
        self.action_provider = None;
        self.published_commands = None;
        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.project_context_row(tree);
            self.project_tour(tree);
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.action_provider = cx.action_provider();
        self.tour.obscured = !cx.modals.is_empty();
        if let Some(tree) = cx.tree.as_deref_mut() {
            self.capture_edits(tree);
        }
        self.settle_delete(cx);
        self.settle_menu(cx);
        let pending = std::mem::take(&mut *self.intents.borrow_mut());
        for intent in pending {
            self.settle(cx, intent);
        }
        self.settle_task_context(cx);
        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut())
            && mount.project(tree, &self.model, &self.status, &self.intents, &mut self.inspected)
        {
            self.tour.signal(TourAction::Project);
        }
        self.retire_stale_context(cx);
        if !cx.modals.is_empty() && self.task_context.as_ref().is_some_and(TaskContextMenu::is_open) {
            self.tour.signal(TourAction::Context);
        }
        if let Some(tree) = cx.tree.as_deref_mut() {
            if let Some(nodes) = self.mounted.as_mut().and_then(|mount| mount.new_inspector_commands.take()) {
                for (node, key) in nodes.into_iter().zip([APPLY, CANCEL]) {
                    cx.app.bind_action_button(tree, node, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                        .expect("ordinary mounted inspector action Button");
                }
            }
            self.project_context_row(tree);
            self.project_menus(tree, Some(cx.app));
            self.project_tour(tree);
        }
        if let Some(form) = self
            .mounted
            .as_ref()
            .and_then(|mount| mount.inspector.as_ref())
        {
            form.sync_choices(cx)
                .expect("live task form choices synchronize at the post-route owner boundary");
        }
        self.publish_command_facts(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        self.capture_edits(tree);
        self.model.borrow_mut().set_today(Local::now().date_naive());
        if let Some(mount) = &mut self.mounted
            && mount.project(tree, &self.model, &self.status, &self.intents, &mut self.inspected)
        {
            self.tour.signal(TourAction::Project);
        }
        self.project_menus(tree, None);
        self.project_tour(tree);
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
