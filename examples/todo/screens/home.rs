#[cfg(test)]
use super::super::model::Edit;
use super::{
    super::{
        app::todo_theme,
        model::{Counts, DateFilter, Planner, SortField, StatusFilter, TaskId},
        views::{
            footer::FooterView,
            inspector::TaskForm,
            projects::{mount_projects, scope_for_node},
            tasks::{TaskSource, mount_task_list, sort_field, sort_key},
            toolbar::{ToolbarMenus, ToolbarView},
        },
    },
    overlays::{
        APPLY, CANCEL, DELETE, MenuCommand, NEW_TASK, NewTask, PlannerMenu, SET_COMPLETED, TASK_ACTIONS, TaskActionSubject, TaskCommand, TaskContextMenu,
        TaskTargets, ThemeChoice, confirm_delete,
    },
};
use chrono::Local;
#[cfg(test)]
use halcyon::{core::widget_tree::NodeId, prelude::TextField, widgets::progress_bar::ProgressBar};
use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        composition::{ListViewMount, Memoized, flex, mount},
        event::FusedInputEvent,
        layout::FlexParams,
        math::Point,
        widget::Widget,
        widget_tree::{WidgetAccessError, WidgetHandle, WidgetTree},
    },
    model::dialog::DialogHandle,
    prelude::{Button, Flex},
    runtime::actions::{
        ActionClaim, ActionContinuation, ActionDefinition, ActionExposure, ActionFacts, ActionId, ActionOutcome, ActionProviderId, ActionRefusal,
        ActionRequest, ActionSubject, ActionTarget,
    },
    widgets::{
        list_view::{ListView, RowId},
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy, SplitPaneRatios},
        tabular_view::{
            data_adapter::{OrderRevision, SortOperation},
            intents::SortDirection,
        },
        tree_view::TreeView,
    },
};
#[cfg(test)]
use std::cell::Cell;
use std::{cell::RefCell, rc::Rc};

const INSPECTOR_INITIAL_RATIO: f32 = 0.634;

const VISIBLE_DIVIDER: SplitPaneInteractionPolicy = SplitPaneInteractionPolicy {
    divider_visibility: SplitPaneDividerVisibility::OnInteraction,
};

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "inspector_tests.rs"]
mod inspector_tests;

enum Intent {
    Status(StatusFilter),
    Date(DateFilter),
    Select(TaskId),
    Inspect(TaskId),
    ClearCurrent,
    Theme(ThemeChoice),
    NewTask,
    Created(bool),
    RowCompleted(bool),
    Apply(TaskId),
    Cancel(TaskId),
    RowContext(TaskId, Point, Vec<TaskId>),
}

// NOTE: The screen recreates this bundle at mount; its views retain the handles captured from that tree.
struct Mounted {
    summary:             Memoized<Planner, (Counts, usize)>,
    toolbar:                ToolbarView,
    footer:                 FooterView,
    projects:               WidgetHandle<TreeView>,
    project_focus:          Option<u64>,
    task_region:            WidgetHandle<dyn Widget>,
    task_pane:              WidgetHandle<Flex>,
    task_split_ratios:      SplitPaneRatios,
    tasks:                  ListViewMount<TaskSource>,
    order_input:            u64,
    order_revision:         Option<OrderRevision>,
    inspector:              Option<TaskForm>,
    new_inspector_commands: Option<[WidgetHandle<Button>; 2]>,
    selection_available:    bool,
}

impl Mounted {
    fn confirmed_sort(&self, tree: &mut WidgetTree) -> (SortField, SortDirection) {
        tree.read_widget(self.tasks.handle(), |list| {
            list.applied_sort().and_then(|snapshot| {
                let term = snapshot.spec.terms.first()?;
                Some((sort_field(&term.key)?, term.direction))
            })
        })
        .expect("current TODO task ListView")
        .unwrap_or((SortField::Due, SortDirection::Ascending))
    }

    fn request_sort(&self, tree: &mut WidgetTree, field: SortField, direction: SortDirection) {
        let _ = tree
            .update_widget(self.tasks.handle(), |list, _| {
                list.request_sort(SortOperation::SetDirection {
                    key: sort_key(field),
                    direction,
                    additive: false,
                })
            })
            .expect("current TODO task ListView sort request");
    }

    fn project_inspector(&mut self, tree: &mut WidgetTree, model: &Rc<RefCell<Planner>>, current: Option<TaskId>) {
        let Some(id) = current else {
            self.new_inspector_commands = None;
            if let Some(inspector) = self.inspector.take() {
                let region = tree.resolve_widget(&self.task_region).expect("current task region");
                let split = tree.widget_handle::<SplitPane>(region).expect("current task/inspector split");
                self.task_split_ratios = tree
                    .read_widget(&split, SplitPane::preferred_ratios)
                    .expect("current task/inspector preferences")
                    .expect("valid task/inspector preferences");
                let form = tree.resolve_widget(&inspector.root).expect("current inspector root");
                tree.replace_widget_only(region, Box::new(Flex::column()));
                self.task_region = tree.widget_handle::<Flex>(region).expect("restored task column").erase();
                tree.remove_node(form);
            }
            return;
        };

        // Change the layout owner around the task list. The list and its
        // scrolling and selection owners keep their original nodes.
        if self.inspector.is_none() {
            let region = tree.resolve_widget(&self.task_region).expect("current task region");
            let inspector = TaskForm::mount(tree, region, model, id);
            let task_pane = tree.resolve_widget(&self.task_pane).expect("current task pane");
            let form = tree.resolve_widget(&inspector.root).expect("new inspector root");
            let split = SplitPane::horizontal(task_pane, form)
                .with_compact_gutter(true)
                .initial_ratio(INSPECTOR_INITIAL_RATIO)
                .with_preferred_ratios(self.task_split_ratios)
                .leading_min(410.0)
                .trailing_min(300.0)
                .with_interaction_policy(VISIBLE_DIVIDER);

            tree.replace_widget_only(region, Box::new(split));
            self.task_region = tree.widget_handle::<SplitPane>(region).expect("task/inspector split").erase();
            self.inspector = Some(inspector);
        }

        let inspector = self.inspector.as_mut().expect("mounted inspector");
        if inspector.project(tree, model, id) {
            self.new_inspector_commands = None;
        }

        let has_draft = model.borrow().has_draft(id);
        if !has_draft {
            self.new_inspector_commands = None;
        }

        if let Some(nodes) = inspector.project_actions(tree, has_draft, || [Button::with_text("Apply"), Button::with_text("Cancel")]) {
            self.new_inspector_commands = Some(nodes);
        }
    }

    fn project(&mut self, tree: &mut WidgetTree, model: &Rc<RefCell<Planner>>, status: &str) -> bool {
        let mut project_changed = false;
        let project_key = tree
            .read_widget(&self.projects, |projects| projects.selection_state().focus_key)
            .expect("current project selection");

        if self.project_focus != project_key {
            self.project_focus = project_key;
            if let Some(scope) = project_key.and_then(scope_for_node) {
                let mut planner = model.borrow_mut();
                project_changed = planner.filters().project != scope;
                planner.filter(|filters| filters.project = scope);
            }
        }

        // Settle provider deaths before observing this projection's real selection/focus.
        let version = model.borrow().order_input_revision();
        if self.order_input != version {
            tree.update_widget(self.tasks.handle(), |list, _| list.refresh_visible_cells())
                .expect("current TODO task ListView refresh");
            let body = self.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_paint_dirty(body);
            self.order_input = version;
        }

        let focused_row = tree
            .read_widget(self.tasks.handle(), ListView::focused_row)
            .expect("current TODO task ListView focus");
        let selected = tree
            .read_widget(self.tasks.handle(), ListView::selection_count)
            .expect("current TODO task selection");

        let mut planner = model.borrow_mut();
        if planner.current().is_none()
            && let Some(row) = focused_row
        {
            // A filter can clear current while the list keeps its focus. Select only admits visible tasks.
            planner.select(TaskId(row.raw()));
        }

        let selection_available = planner.current().is_some();
        // SPEC-HAL-427 INV-427-KEY. This Mounted keeps one Planner. Its checked
        // order-input revision covers committed data, filters and the calendar.
        // Selection, status and unapplied drafts do not affect either count.
        let (counts, matching) = *self.summary.get(&planner);
        drop(planner);

        if self.selection_available != selection_available {
            self.selection_available = selection_available;
            tree.request_widget_enabled_handle(&self.toolbar.actions, selection_available)
                .expect("mounted DropdownMenu supports ordinary availability");
        }

        let revision = tree
            .read_widget(self.tasks.handle(), |list| list.applied_sort().map(|snapshot| snapshot.order_revision))
            .expect("current TODO task sort snapshot");

        if self.order_revision != revision {
            self.order_revision = revision;
            let body = self.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_layout_dirty(body);
        }

        self.footer.project(tree, counts, matching, selected, status);

        project_changed
    }
}

struct PendingDelete {
    targets:      TaskTargets,
    dialog:       DialogHandle,
    continuation: Option<ActionContinuation>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CommandFacts {
    current:         Option<TaskId>,
    inspected:       Option<TaskId>,
    order_revision:  u64,
    editor_revision: u64,
    delete_pending:  bool,
}

pub struct TodoScreen {
    model:              Rc<RefCell<Planner>>,
    inspected:          Option<TaskId>,
    intents:            Rc<RefCell<Vec<Intent>>>,
    mounted:            Option<Mounted>,
    status:             String,
    actions_menu:       PlannerMenu,
    sort_menu:          PlannerMenu,
    theme_menu:         PlannerMenu,
    task_context:       Option<TaskContextMenu>,
    delete:             Option<PendingDelete>,
    rebuild:            bool,
    action_provider:    Option<ActionProviderId>,
    published_commands: Option<CommandFacts>,
}

impl TodoScreen {
    pub fn new() -> Self {
        Self {
            model:              Rc::new(RefCell::new(Planner::new(Local::now().date_naive()))),
            inspected:          None,
            intents:            Rc::new(RefCell::new(Vec::new())),
            mounted:            None,
            status:             String::new(),
            actions_menu:       PlannerMenu::new(),
            sort_menu:          PlannerMenu::new(),
            theme_menu:         PlannerMenu::new(),
            task_context:       None,
            delete:             None,
            rebuild:            true,
            action_provider:    None,
            published_commands: None,
        }
    }

    fn notify(&mut self, cx: &mut ScreenContext<'_>, message: impl Into<String>) {
        self.status = message.into();
        cx.push_toast(self.status.clone(), 4200, None);
    }

    fn drain_values(&mut self, cx: &ScreenContext<'_>) {
        let Some(mount) = &mut self.mounted else { return };

        let query = mount.toolbar.take_query(cx);
        let edits = mount.inspector.as_mut().map(|form| form.drain(cx));

        // No form boundary or widget borrow overlaps application mutation.
        let mut model = self.model.borrow_mut();
        if let Some(edits) = edits {
            edits.apply(&mut model);
        }

        if let Some(query) = query
            && model.filters().query != query
        {
            model.filter(|filters| filters.query = query);
            self.status.clear();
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
            MenuCommand::Tasks(command, targets) => {
                self.settle_task_command(cx, command, targets);
            }
            MenuCommand::Sort(field, direction) => {
                if let (Some(mount), Some(tree)) = (&self.mounted, cx.tree.as_deref_mut()) {
                    mount.request_sort(tree, field, direction);
                }
            }
            MenuCommand::Theme(choice) => self.settle(cx, Intent::Theme(choice)),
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

        let tasks: Option<Vec<_>> = {
            let model = self.model.borrow();
            targets.iter().map(|&id| model.task(id).cloned()).collect()
        };

        if let Some(tasks) = tasks {
            self.task_context = TaskContextMenu::open(cx, id, point, &tasks.iter().collect::<Vec<_>>());
        }
    }

    fn project_context_row(&self, tree: &mut WidgetTree) {
        let Some(mount) = &self.mounted else { return };

        let context_row = self
            .task_context
            .as_ref()
            .and_then(TaskContextMenu::open_target)
            .map(|task| RowId::from_raw(task.0));

        if tree
            .update_widget(mount.tasks.handle(), |list, _| list.set_context_row(context_row))
            .expect("current TODO task contextual row")
        {
            let body = mount.tasks.body_node(tree).expect("current TODO task body");
            tree.mark_paint_dirty(body);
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
        self.drain_values(cx);

        match intent {
            Intent::Status(status) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().status != status {
                    model.filter(|filters| filters.status = status);
                }
            }
            Intent::Date(date) => {
                self.status.clear();
                let mut model = self.model.borrow_mut();
                if model.filters().date != date {
                    model.filter(|filters| filters.date = date);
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
            Intent::Theme(choice) => match choice {
                ThemeChoice::Light => cx.app.set_theme(todo_theme(false)),
                ThemeChoice::Dark => cx.app.set_theme(todo_theme(true)),
                ThemeChoice::System => cx.app.follow_system_theme(todo_theme(false), todo_theme(true)),
            },
            Intent::NewTask => {
                let intents = Rc::clone(&self.intents);
                cx.nav_open_modal(Box::new(NewTask::new(Rc::clone(&self.model), move |visible| {
                    intents.borrow_mut().push(Intent::Created(visible));
                })));
            }
            Intent::Created(visible) => {
                self.notify(cx, if visible { "Task created." } else { "Task created. Current filters hide it." });
            }
            Intent::RowCompleted(value) => {
                self.status = if value { "Task marked completed." } else { "Task reopened." }.into();
            }
            Intent::Apply(id) => {
                let result = self.model.borrow_mut().apply(id);

                match result {
                    Ok(true) => {
                        let message = if self.model.borrow().contains_visible(id) {
                            "Changes applied in memory."
                        } else {
                            "Changes applied. Current filters hide the task."
                        };
                        self.notify(cx, message);
                    }
                    Ok(false) => {}
                    Err(error) => self.notify(cx, error),
                }
            }
            Intent::Cancel(id) => {
                if self.model.borrow_mut().cancel(id) {
                    self.status = "Unapplied edits discarded.".into();
                }
            }
            Intent::RowContext(id, point, targets) => self.open_task_context(cx, id, point, targets),
        }
    }

    fn project_menus(&mut self, tree: &mut WidgetTree, mut app: Option<&mut halcyon::core::app::AppContext>) {
        let Some(mount) = &self.mounted else {
            return;
        };

        let multiple = tree
            .read_widget(mount.tasks.handle(), |list| list.selection_count() > 1)
            .expect("current TODO task menu selection");
        let items = (self.action_provider.is_some() && app.is_some())
            .then(|| {
                let planner = self.model.borrow();
                self.actions_menu.prepare_task(planner.current().and_then(|id| planner.task(id)), multiple)
            })
            .flatten();

        if let Some(items) = items {
            let bindings = self.actions_menu.action_bindings(self.action_provider.as_ref().unwrap());
            app.as_deref_mut()
                .unwrap()
                .set_action_dropdown_bindings_handle(tree, &mount.toolbar.actions, items, bindings)
                .expect("unique task command leaves");
        }

        let (field, direction) = mount.confirmed_sort(tree);
        if let Some(items) = self.sort_menu.prepare_sort(field, direction) {
            tree.update_widget(&mount.toolbar.sort, |menu, effects| {
                menu.set_actions(items);
                effects.invalidate_paint();
            })
            .expect("current sort menu");
        }

        if let Some(app) = app
            && let Some(items) = self.theme_menu.prepare_theme(ThemeChoice::selected(app))
        {
            tree.update_widget(&mount.toolbar.theme, |menu, effects| {
                menu.set_actions(items);
                effects.invalidate_paint();
            })
            .expect("current theme menu");
        }
    }

    fn publish_command_facts(&mut self, cx: &mut ScreenContext<'_>) {
        let facts = {
            let planner = self.model.borrow();
            CommandFacts {
                current:         planner.current(),
                inspected:       self.inspected,
                order_revision:  planner.order_input_revision(),
                editor_revision: planner.editor_revision(),
                delete_pending:  self.delete.is_some(),
            }
        };

        if self.published_commands.replace(facts) != Some(facts) {
            cx.invalidate_actions();
        }
    }

    fn project_settled_inspector(&mut self, cx: &mut ScreenContext<'_>) {
        if self.inspected.is_some_and(|id| !self.model.borrow().contains_visible(id)) {
            self.inspected = None;
        }

        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut()) {
            mount.project_inspector(tree, &self.model, self.inspected);
        }
    }
}

impl Screen for TodoScreen {
    fn action_definitions(&self) -> &[ActionDefinition] {
        &TASK_ACTIONS
    }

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

    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain_values(cx);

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
                    } else {
                        ActionOutcome::Rejected(ActionRefusal::InvalidRequest)
                    }
                }
                _ => match (TaskCommand::from_request(request), target.targets()) {
                    (Some(command), Some(targets)) => self.settle_task_command(cx, command, targets),
                    _ => ActionOutcome::Rejected(ActionRefusal::InvalidRequest),
                },
            }
        } else {
            ActionOutcome::Rejected(ActionRefusal::InvalidRequest)
        };

        self.publish_command_facts(cx);

        outcome
    }

    fn complete_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        self.drain_values(cx);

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

    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }

        let (root, ()) = cx.mount(flex(Flex::column(), ()).capture()).expect("TODO root composition");
        let tree = &mut *cx.tree;
        let root = tree.resolve_widget(&root).expect("new TODO root");

        let (query, selection_available) = {
            let model = self.model.borrow();
            (model.filters().query.clone(), model.current().is_some())
        };
        let status_intents = Rc::clone(&self.intents);
        let date_intents = Rc::clone(&self.intents);

        let toolbar = ToolbarView::mount(
            tree,
            root,
            &query,
            ToolbarMenus {
                actions: self.actions_menu.trigger("Actions", !selection_available),
                sort:    self.sort_menu.trigger("Sort", false),
                theme:   self.theme_menu.trigger("Theme", false),
            },
            move |status| status_intents.borrow_mut().push(Intent::Status(status)),
            move |date| date_intents.borrow_mut().push(Intent::Date(date)),
        );

        cx.app
            .bind_action_button_handle(tree, &toolbar.new_task, ActionExposure::new(NEW_TASK.request(()), ActionTarget::contextual()))
            .expect("ordinary mounted new task Button");

        cx.app
            .enroll_action_dropdown_handle(tree, &toolbar.actions)
            .expect("ordinary mounted task DropdownMenu");

        // SplitPane needs installed child identities. Replace this construction
        // Flex before layout; its temporary handle is never retained afterward.
        let (split, ()) = mount(tree, root, flex(Flex::row(), ()).with_flex(FlexParams::flexible(1.0)).capture()).expect("TODO workspace construction root");
        let split = tree.resolve_widget(&split).expect("new workspace root");
        let (project_pane, ()) = mount(tree, split, flex(Flex::column().with_spacing(2.0), ()).capture()).expect("TODO project pane");
        let project_node = tree.resolve_widget(&project_pane).expect("new project pane");
        let projects = mount_projects(tree, project_node);

        let (right, ()) = mount(tree, split, flex(Flex::column(), ()).capture()).expect("TODO task region");
        let region = tree.resolve_widget(&right).expect("new task region");
        let (task_pane, ()) =
            mount(tree, region, flex(Flex::column().with_spacing(2.0), ()).with_flex(FlexParams::flexible(1.0)).capture()).expect("TODO task pane");
        let task_node = tree.resolve_widget(&task_pane).expect("new task pane");
        let focus = Rc::clone(&self.intents);
        let inspect = Rc::clone(&self.intents);
        let complete = Rc::clone(&self.intents);
        let context = Rc::clone(&self.intents);

        let tasks = mount_task_list(
            tree,
            task_node,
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

        tree.replace_widget_only(
            split,
            Box::new(
                SplitPane::horizontal(project_node, region)
                    .with_compact_gutter(true)
                    .initial_ratio(0.181)
                    .leading_min(188.0)
                    .trailing_min(718.0)
                    .with_interaction_policy(VISIBLE_DIVIDER),
            ),
        );

        let footer = FooterView::mount(tree, root, cx.app.theme.padding.m);

        let mut mounted = Mounted {
            // SPEC-HAL-427 INV-427-MEMO-PROJECTION. Cache the calculation only.
            // Every project call below still performs all checked footer writes.
            summary: Memoized::new(Planner::order_input_revision, |planner| (planner.counts(), planner.matching_count())),
            toolbar,
            footer,
            projects,
            project_focus: None,
            task_region: right.erase(),
            task_pane,
            task_split_ratios: SplitPaneRatios::new(INSPECTOR_INITIAL_RATIO, INSPECTOR_INITIAL_RATIO).expect("valid authored inspector ratios"),
            tasks,
            order_input: 0,
            order_revision: None,
            inspector: None,
            new_inspector_commands: None,
            selection_available,
        };

        mounted.project(tree, &self.model, &self.status);
        mounted.project_inspector(tree, &self.model, self.inspected);
        self.mounted = Some(mounted);
        self.project_menus(tree, Some(cx.app));
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
        self.actions_menu.dismiss();
        self.sort_menu.dismiss();
        self.theme_menu.dismiss();
        self.action_provider = None;
        self.published_commands = None;

        if let Some(menu) = self.task_context.take() {
            menu.dismiss();
        }

        if let Some(tree) = cx.tree.as_deref_mut() {
            let retired = self
                .mounted
                .as_ref()
                .is_some_and(|mount| matches!(tree.resolve_widget(mount.tasks.handle()), Err(WidgetAccessError::RetiredMount)));
            if !retired {
                self.project_context_row(tree);
            }
        }
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        self.action_provider = cx.action_provider();
        self.drain_values(cx);
        self.model.borrow_mut().set_today(Local::now().date_naive());

        self.settle_delete(cx);
        self.settle_menu(cx);

        let pending = std::mem::take(&mut *self.intents.borrow_mut());
        for intent in pending {
            self.settle(cx, intent);
        }

        self.settle_task_context(cx);
        if let (Some(mount), Some(tree)) = (&mut self.mounted, cx.tree.as_deref_mut()) {
            mount.project(tree, &self.model, &self.status);
        }

        self.project_settled_inspector(cx);
        self.retire_stale_context(cx);

        if let Some(tree) = cx.tree.as_deref_mut() {
            if let Some(nodes) = self.mounted.as_mut().and_then(|mount| mount.new_inspector_commands.take()) {
                for (handle, key) in nodes.into_iter().zip([APPLY, CANCEL]) {
                    cx.app
                        .bind_action_button_handle(tree, &handle, ActionExposure::new(key.request(()), ActionTarget::contextual()))
                        .expect("ordinary mounted inspector action Button");
                }
            }

            self.project_context_row(tree);
            self.project_menus(tree, Some(cx.app));
        }

        if let Some(form) = self.mounted.as_mut().and_then(|mount| mount.inspector.as_mut()) {
            form.sync_choices(cx)
                .expect("live task form choices synchronize at the post-route owner boundary");
        }

        self.publish_command_facts(cx);
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        if let Some(mount) = &mut self.mounted {
            mount.project(tree, &self.model, &self.status);
        }

        self.project_menus(tree, None);
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    use halcyon::core::{
        app::{AppContext, ModalStack, NavCommand, ScreenStack},
        event::{Event, EventPhase, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode},
        widget::EventContext,
    };

    fn flush(todo: &mut TodoScreen, cx: &mut ScreenContext<'_>, tree: &mut WidgetTree) {
        let mut settlement = ScreenContext::new(&mut *cx.app, &mut *cx.screens, &mut *cx.modals, Some(tree));
        todo.flush_pending_actions(&mut settlement);
    }

    #[test]
    fn hosted_leave_preserves_live_cleanup_and_accepts_retired_task_mount() {
        use halcyon::core::widget_tree::WidgetAccessError;

        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let (parent, ()) = mount(&mut tree, root, flex(Flex::column(), ()).capture()).unwrap();
        let (peer, ()) = mount(&mut tree, root, flex(Flex::row(), ()).capture()).unwrap();
        let parent_node = tree.resolve_widget(&parent).unwrap();
        let peer_node = tree.resolve_widget(&peer).unwrap();

        todo.mount(&mut ScreenFrameContext {
            app: &mut app,
            tree: &mut tree,
            parent_node,
        });
        let children = tree.children(parent_node);
        assert_eq!(children.len(), 1);
        let old_root = tree.widget_handle::<Flex>(children[0]).unwrap();
        let old_list = todo.mounted.as_ref().unwrap().tasks.handle().clone();
        assert!(tree.update_widget(&old_list, |list, _| list.set_context_row(Some(RowId::from_raw(1)))).unwrap());

        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
            todo.on_leave(&mut cx);
        }
        assert_eq!(tree.resolve_widget(&old_root).unwrap(), children[0]);
        assert!(!tree.update_widget(&old_list, |list, _| list.set_context_row(None)).unwrap(), "live leave must clear the actual contextual row");
        assert!(todo.task_context.is_none());
        assert!(todo.action_provider.is_none());
        assert!(todo.published_commands.is_none());

        // A host can retire its content before delivering the child's leave.
        tree.remove_node(tree.resolve_widget(&old_root).unwrap());
        assert_eq!(tree.resolve_widget(&old_list), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&old_root), Err(WidgetAccessError::RetiredMount));
        assert!(tree.children(parent_node).is_empty());
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
            todo.on_leave(&mut cx);
        }
        assert_eq!(tree.resolve_widget(&old_list), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&parent).unwrap(), parent_node);
        assert_eq!(tree.resolve_widget(&peer).unwrap(), peer_node);
        assert_eq!(tree.children(root), [parent_node, peer_node]);

        todo.mount(&mut ScreenFrameContext {
            app: &mut app,
            tree: &mut tree,
            parent_node,
        });
        let fresh_list = todo.mounted.as_ref().unwrap().tasks.handle().clone();
        let fresh_root = tree.widget_handle::<Flex>(tree.children(parent_node)[0]).unwrap();
        assert_ne!(fresh_list, old_list);
        assert_ne!(fresh_root, old_root);
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
            todo.flush_pending_actions(&mut cx);
        }
        todo.update(&mut tree);
        assert_eq!(tree.read_widget(&fresh_list, ListView::selection_count).unwrap(), 0);
        assert!(
            tree.update_widget(&fresh_list, |list, _| list.set_context_row(Some(RowId::from_raw(1))))
                .unwrap()
        );
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
            todo.on_leave(&mut cx);
        }
        assert!(!tree.update_widget(&fresh_list, |list, _| list.set_context_row(None)).unwrap());
        assert_eq!(tree.resolve_widget(&old_list), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&parent).unwrap(), parent_node);
        assert_eq!(tree.resolve_widget(&peer).unwrap(), peer_node);
        assert_eq!(tree.children(root), [parent_node, peer_node]);
    }

    #[test]
    fn confirmed_deletion_refreshes_real_selection_before_the_same_footer_projection() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);

        {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            todo.mount(&mut cx);
        }

        let mounted = todo.mounted.as_mut().unwrap();
        let host = tree.resolve_widget(mounted.tasks.handle()).unwrap();
        let body = mounted.tasks.body_node(&tree).unwrap();
        let status = mounted.footer.status.clone();

        // Normal ListView interaction policy, not a second selection owner.
        let owner = tree.widget_id_for_node(host).unwrap();
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut event_cx = EventContext::new(owner, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        let event = Event::Key(KeyEvent {
            key_code:     KeyCode::Home,
            physical_key: PhysicalKeyCode::Unknown,
            is_down:      true,
            is_repeat:    false,
            modifiers:    Modifiers::default(),
            text:         None,
        });

        assert!(
            tree.node_mut(host)
                .unwrap()
                .widget_mut()
                .handle_event(&mut event_cx, &event, EventPhase::Target)
        );
        assert_eq!(tree.read_widget(mounted.tasks.handle(), ListView::selection_count).unwrap(), 1);
        let selected = tree.read_widget(mounted.tasks.handle(), ListView::focused_row).unwrap().unwrap();

        mounted.project(&mut tree, &todo.model, "");
        assert!(tree.read_widget(&status, |l| l.text.starts_with("1 task selected")).unwrap());

        assert!(todo.model.borrow_mut().delete(TaskId(selected.raw())));
        // Exactly one call: no layout/second update may conceal a stale count or dead focus.
        mounted.project(&mut tree, &todo.model, "Task deleted.");

        assert_eq!(tree.read_widget(mounted.tasks.handle(), ListView::selection_count).unwrap(), 0);
        assert_eq!(tree.read_widget(mounted.tasks.handle(), ListView::focused_row).unwrap(), None);
        assert_eq!(tree.read_widget(&status, |l| l.text.clone()).unwrap(), "0 tasks selected · Task deleted.");
        assert_eq!(tree.read_widget(&mounted.footer.counts[0], |r| r.value().to_owned()).unwrap(), "71");
        assert_eq!(tree.resolve_widget(mounted.tasks.handle()).unwrap(), host);
        assert_eq!(mounted.tasks.body_node(&tree).unwrap(), body);
    }

    #[test]
    fn typed_form_cancel_retires_pending_action_binding_metadata() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let id = TaskId(1);
        todo.inspected = Some(id);
        assert!(todo.model.borrow_mut().edit(id, Edit::Title("Initial draft".into())));

        {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            todo.mount(&mut cx);
        }

        let retired = todo.mounted.as_ref().unwrap().new_inspector_commands.clone().unwrap();
        let form = todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root.clone();
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));

        todo.settle(&mut cx, Intent::Cancel(id));
        todo.flush_pending_actions(&mut cx);

        let mounted = todo.mounted.as_ref().unwrap();
        assert!(mounted.new_inspector_commands.is_none());
        assert_eq!(mounted.inspector.as_ref().unwrap().root, form);
        assert!(retired.into_iter().all(|handle| cx.tree.as_deref().unwrap().resolve_widget(&handle).is_err()));
        assert!(!todo.model.borrow().has_draft(id));
    }

    #[test]
    fn footer_recipes_preserve_live_handles_counts_projection_and_wrap() {
        use halcyon::{
            core::{
                app::build_scene,
                event::KeyboardAuthorityMode,
                layout::Constraints,
                layout_transition::ActiveLayoutTransitions,
                math::Size,
                scene::{SceneGraph, SceneNode},
                transition::TransitionLayer,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };

        fn captions(nodes: &[SceneNode], output: &mut Vec<String>) {
            for node in nodes {
                match node {
                    SceneNode::Text(text) => output.push(text.text.clone()),
                    SceneNode::RetainedFragment(fragment) => captions(&fragment.children, output),
                    SceneNode::Clip(clip) => captions(&clip.children, output),
                    SceneNode::Layer(layer) => captions(&layer.children, output),
                    SceneNode::Scroll(scroll) => captions(&scroll.children, output),
                    _ => {}
                }
            }
        }

        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);

        {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            todo.mount(&mut cx);
        }

        tree.set_flex(tree.children(root)[0], FlexParams::flexible(1.0));
        let mounted = todo.mounted.as_ref().unwrap();
        let counts = mounted.footer.counts.clone();
        let progress = mounted.footer.progress.clone();
        let labels = [mounted.footer.completion.clone(), mounted.footer.matches.clone(), mounted.footer.status.clone()];
        let nodes: Vec<_> = counts
            .iter()
            .map(|handle| tree.resolve_widget(handle).unwrap())
            .chain(std::iter::once(tree.resolve_widget(&progress).unwrap()))
            .chain(labels.iter().map(|handle| tree.resolve_widget(handle).unwrap()))
            .collect();
        let identities: Vec<_> = nodes.iter().map(|&node| tree.widget_id_for_node(node).unwrap()).collect();
        let stats = tree.parent(nodes[0]).unwrap();
        let footer = tree.parent(stats).unwrap();
        let band = tree.parent(footer).unwrap();

        assert_eq!(tree.children(band).len(), 2);
        let groups = tree.children(footer);
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[2], stats);
        assert_eq!(tree.children(stats), &nodes[..4]);
        let completion_group = tree.parent(nodes[4]).unwrap();
        assert_eq!(tree.node(completion_group).unwrap().flex, FlexParams::fixed(320.0));
        assert_eq!(tree.node(nodes[4]).unwrap().flex, FlexParams::fixed(158.0));
        assert_eq!(tree.node(groups[1]).unwrap().flex, FlexParams::flexible(1.0));

        let mut text = FontManagerTextEngine::new_with_system_ui();
        let icons = halcyon::core::icons::builtin_registry();
        let mut transitions = TransitionLayer::new();
        let mut active = ActiveLayoutTransitions::new();
        let mut triggers = Vec::new();
        let mut ticker = halcyon::core::app::EngineTicker::new(std::time::Instant::now());

        let mut frame = |tree: &mut WidgetTree, width| -> SceneGraph {
            ticker.begin_frame();
            build_scene(
                tree,
                root,
                Constraints::tight(Size::new(width, 660.0)),
                &app.theme,
                &mut text,
                &icons,
                0,
                0.016,
                &mut transitions,
                &mut active,
                None,
                1.0,
                None,
                None,
                false,
                &mut triggers,
                None,
                None,
                KeyboardAuthorityMode::Navigation,
            )
        };

        let initial = frame(&mut tree, 1080.0);
        let initial_counts = todo.model.borrow().counts();
        let initial_summary = todo.mounted.as_ref().unwrap().summary.get(&todo.model.borrow());
        let mut ink = Vec::new();
        captions(&initial.root, &mut ink);

        assert!(ink.contains(&format!("{}/{} completed · {:.0}%", initial_counts.completed, initial_counts.total, initial_counts.progress() * 100.0)));

        todo.status = "Summary reused".into();
        todo.update(&mut tree);
        assert!(Rc::ptr_eq(&initial_summary, &todo.mounted.as_ref().unwrap().summary.get(&todo.model.borrow())));
        assert!(tree.read_widget(&labels[2], |label| label.text.ends_with(" · Summary reused")).unwrap());
        frame(&mut tree, 1080.0);

        let geometry: Vec<_> = nodes.iter().map(|&node| tree.get_absolute_paint_rect(node).unwrap()).collect();
        todo.update(&mut tree);

        for &node in &nodes {
            assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint, "unchanged footer projection must report no effect");
        }

        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();

        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            assert!(matches!(
                todo.settle_task_command(&mut cx, TaskCommand::SetCompleted(true), TaskTargets::Context(Rc::from([TaskId(1)]))),
                ActionOutcome::Handled
            ));
            todo.settle(&mut cx, Intent::Status(StatusFilter::Completed));
        }

        todo.update(&mut tree);

        assert!(tree.node(nodes[4]).unwrap().dirty_paint);
        assert!(!tree.node(nodes[4]).unwrap().dirty_layout, "progress has only a paint effect");
        for (index, handle) in counts.iter().enumerate() {
            let current = todo.model.borrow().counts();
            let expected = [current.total, current.today, current.overdue, current.completed][index].to_string();
            assert_eq!(tree.read_widget(handle, |readout| readout.value().to_owned()).unwrap(), expected);
        }
        assert_eq!(tree.read_widget(&progress, ProgressBar::value).unwrap(), todo.model.borrow().counts().progress());
        assert!(tree.node(nodes[3]).unwrap().dirty_layout, "changed readout is measured");
        assert!(tree.node(nodes[5]).unwrap().dirty_layout, "changed caption is measured");
        assert!(!tree.node(nodes[0]).unwrap().dirty_layout, "unchanged total does no work");

        // Recreate only the local observation closure after the App borrow; the
        // application tree and all eight actual concrete mounts stay unchanged.
        let mut frame = |tree: &mut WidgetTree, width| -> SceneGraph {
            ticker.begin_frame();
            build_scene(
                tree,
                root,
                Constraints::tight(Size::new(width, 660.0)),
                &app.theme,
                &mut text,
                &icons,
                1000,
                0.016,
                &mut transitions,
                &mut active,
                None,
                1.0,
                None,
                None,
                false,
                &mut triggers,
                None,
                None,
                KeyboardAuthorityMode::Navigation,
            )
        };

        for width in [1080.0, 720.0, 1080.0] {
            let scene = frame(&mut tree, width);
            let mut ink = Vec::new();
            captions(&scene.root, &mut ink);
            let count = todo.model.borrow().matching_count();

            assert!(ink.contains(&format!("{count} matching tasks")));
            assert_eq!(nodes.iter().map(|&node| tree.widget_id_for_node(node).unwrap()).collect::<Vec<_>>(), identities);
            assert_eq!(counts, todo.mounted.as_ref().unwrap().footer.counts);
            assert_eq!(labels[0], todo.mounted.as_ref().unwrap().footer.completion);
            let band_rect = tree.get_absolute_paint_rect(footer).unwrap();
            let last = tree.get_absolute_paint_rect(nodes[3]).unwrap();
            assert!((last.right() - (band_rect.right() - app.theme.padding.m)).abs() < 0.01);
            assert!(last.bottom() <= band_rect.bottom());
            assert_eq!(tree.get_absolute_paint_rect(nodes[4]).unwrap().width, geometry[4].width);
        }

        todo.update(&mut tree);
        assert!(
            nodes
                .iter()
                .all(|&node| !tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint)
        );
    }

    #[test]
    fn view_summary_todo_key_tracks_filters_calendar_and_committed_data() {
        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        todo.mount(&mut ScreenFrameContext {
            app:         &mut app,
            tree:        &mut tree,
            parent_node: root,
        });
        let mounted = todo.mounted.as_mut().unwrap();
        let handles = [mounted.footer.completion.clone(), mounted.footer.matches.clone(), mounted.footer.status.clone()];
        let nodes = handles.each_ref().map(|handle| tree.resolve_widget(handle).unwrap());
        let snapshot = |mounted: &Mounted| {
            let planner = todo.model.borrow();
            let current = mounted.summary.get(&planner);
            assert_eq!(*current, (planner.counts(), planner.matching_count()));
            current
        };
        let original = snapshot(mounted);

        // Use the ordinary ListView keyboard owner to change actual selection.
        let host = tree.resolve_widget(mounted.tasks.handle()).unwrap();
        let owner = tree.widget_id_for_node(host).unwrap();
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut event_cx = EventContext::new(owner, tree_ptr, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        let event = Event::Key(KeyEvent {
            key_code:     KeyCode::Home,
            physical_key: PhysicalKeyCode::Unknown,
            is_down:      true,
            is_repeat:    false,
            modifiers:    Modifiers::default(),
            text:         None,
        });
        assert!(
            tree.node_mut(host)
                .unwrap()
                .widget_mut()
                .handle_event(&mut event_cx, &event, EventPhase::Target)
        );
        mounted.project(&mut tree, &todo.model, "Selection changed");
        assert!(Rc::ptr_eq(&original, &snapshot(mounted)));
        assert_eq!(tree.read_widget(&handles[2], |label| label.text.clone()).unwrap(), "1 task selected · Selection changed");

        // The Home row is completed. Use the fixture's open task for a draft.
        let edited = TaskId(1);
        assert!(!todo.model.borrow().task(edited).unwrap().completed);
        assert!(todo.model.borrow_mut().edit(edited, Edit::Title("Unapplied draft".into())));
        mounted.project(&mut tree, &todo.model, "Draft pending");
        assert!(Rc::ptr_eq(&original, &snapshot(mounted)));
        assert!(tree.read_widget(&handles[2], |label| label.text.ends_with(" · Draft pending")).unwrap());

        let mut previous = original.clone();
        for filter in [StatusFilter::Completed, StatusFilter::Open, StatusFilter::All] {
            todo.model.borrow_mut().filter(|filters| filters.status = filter);
            mounted.project(&mut tree, &todo.model, "");
            let current = snapshot(mounted);
            assert!(!Rc::ptr_eq(&previous, &current));
            assert_eq!(
                tree.read_widget(&handles[1], |label| label.text.clone()).unwrap(),
                if current.1 == 1 { "1 matching task".into() } else { format!("{} matching tasks", current.1) }
            );
            previous = current;
        }

        let tomorrow = todo.model.borrow().today().succ_opt().unwrap();
        todo.model.borrow_mut().set_today(tomorrow);
        mounted.project(&mut tree, &todo.model, "");
        let tomorrow_summary = snapshot(mounted);
        assert!(!Rc::ptr_eq(&previous, &tomorrow_summary));
        assert_ne!(original.0.today, tomorrow_summary.0.today);
        assert!(todo.model.borrow_mut().apply(edited).unwrap());
        mounted.project(&mut tree, &todo.model, "Saved");
        let saved = snapshot(mounted);
        assert!(!Rc::ptr_eq(&tomorrow_summary, &saved));
        assert!(todo.model.borrow_mut().complete(edited, true));
        mounted.project(&mut tree, &todo.model, "Completed");
        let completed = snapshot(mounted);
        assert!(!Rc::ptr_eq(&saved, &completed));
        assert_eq!(completed.0.completed, original.0.completed + 1);
        assert_eq!(
            tree.read_widget(&handles[0], |label| label.text.clone()).unwrap(),
            format!("{}/{} completed · {:.0}%", completed.0.completed, completed.0.total, completed.0.progress() * 100.0)
        );
        assert_eq!(handles.each_ref().map(|handle| tree.resolve_widget(handle).unwrap()), nodes);
        assert_eq!(*original, (Planner::new(todo.model.borrow().today().pred_opt().unwrap()).counts(), original.1));
    }

    #[test]
    fn theme_menu_trails_one_toolbar_and_preserves_mounted_drafts_across_wrap() {
        use halcyon::{
            core::{
                app::{EngineTicker, layout_tree},
                layout::Constraints,
                math::Size,
                rect_authority::LayoutAuthorityGuard,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };

        let mut todo = TodoScreen::new();
        let mut app = AppContext::new(todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);

        {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            todo.mount(&mut cx);
        }

        tree.set_flex(tree.children(root)[0], FlexParams::flexible(1.0));
        let task = TaskId(1);

        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            todo.settle(&mut cx, Intent::Inspect(task));
        }

        todo.model.borrow_mut().edit(task, Edit::Title("Retained draft".into()));
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));
            todo.flush_pending_actions(&mut cx);
        }

        todo.update(&mut tree);

        let draft = todo.model.borrow().draft(task).unwrap().clone();
        let mount = todo.mounted.as_ref().unwrap();
        let nodes = [
            tree.resolve_widget(mount.tasks.handle()).unwrap(),
            mount.tasks.body_node(&tree).unwrap(),
            tree.resolve_widget(&mount.toolbar.theme).unwrap(),
            tree.resolve_widget(&mount.inspector.as_ref().unwrap().root).unwrap(),
        ];
        let identities = nodes.map(|node| tree.widget_id_for_node(node).unwrap());
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let start = std::time::Instant::now();
        let mut ticker = EngineTicker::new(start);

        for (frame, (choice, width)) in [
            (ThemeChoice::Light, 1080.0),
            (ThemeChoice::Dark, 1080.0),
            (ThemeChoice::System, 900.0),
            (ThemeChoice::Light, 1080.0),
        ]
        .into_iter()
        .enumerate()
        {
            {
                let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
                todo.settle(&mut cx, Intent::Theme(choice));
            }

            todo.project_menus(&mut tree, Some(&mut app));
            assert!(choice == ThemeChoice::selected(&app));
            if app.take_theme_changed() {
                tree.mark_subtree_dirty(root);
            }

            ticker.begin_frame_at(start + std::time::Duration::from_millis(frame as u64 * 16));
            {
                let _layout = LayoutAuthorityGuard::enter();
                layout_tree(&mut tree, root, Constraints::tight(Size::new(width, 660.0)), &app.theme, &mut text, None);
            }

            let mount = todo.mounted.as_ref().unwrap();
            let commands = tree.parent(tree.resolve_widget(&mount.toolbar.sort).unwrap()).unwrap();
            let tip = tree.parent(tree.resolve_widget(&mount.toolbar.theme).unwrap()).unwrap();
            assert_eq!(tree.parent(tip), Some(commands));
            let mut ancestor = tree.parent(commands);
            let toolbar = loop {
                let node = ancestor.unwrap();
                if tree.node(node).unwrap().widget().as_any().is::<halcyon::widgets::Toolbar>() {
                    break node;
                }
                ancestor = tree.parent(node);
            };

            let band = tree.get_absolute_paint_rect(toolbar).unwrap();
            let group = tree.get_absolute_paint_rect(commands).unwrap();
            assert_eq!(band.x, 0.0);
            assert_eq!(band.width, width);
            if width == 1080.0 {
                assert_eq!(
                    tree.get_absolute_paint_rect(tree.resolve_widget(&mount.toolbar.search).unwrap())
                        .unwrap()
                        .center()
                        .y,
                    tree.get_absolute_paint_rect(tree.resolve_widget(&mount.toolbar.theme).unwrap())
                        .unwrap()
                        .center()
                        .y
                );
            } else {
                assert!(group.bottom() <= band.bottom());
            }
            assert!((group.right() - (band.right() - app.theme.padding.m)).abs() < 0.01, "the whole command group trails its actual toolbar line");
            assert_eq!(nodes.map(|node| tree.widget_id_for_node(node).unwrap()), identities);
            assert_eq!(todo.model.borrow().draft(task), Some(&draft));
        }
    }

    fn accept_delete_confirmation(cx: &mut ScreenContext<'_>) {
        use halcyon::{
            core::{
                app::{EngineTicker, layout_tree},
                event::{InteractionDomains, WindowId},
                event_router::EventRouter,
                layout::Constraints,
                math::Size,
                rect_authority::LayoutAuthorityGuard,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::binding_registry::BindingRegistry,
            widgets::button::Button,
        };

        let mut queued = cx.app.take_nav_queue();
        assert_eq!(queued.len(), 1);
        let NavCommand::OpenModal(mut dialog) = queued.remove(0) else {
            panic!("expected the task delete confirmation");
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);

        {
            let mut frame = ScreenFrameContext {
                app:         cx.app,
                tree:        &mut tree,
                parent_node: root,
            };
            dialog.mount(&mut frame);
        }

        let children = tree.children(root);
        let [body] = children.as_slice() else {
            panic!("expected the mounted dialog body");
        };
        let actions = tree.children(*body);
        assert_eq!(actions.len(), 2);
        for (&node, expected) in actions.iter().zip(["Cancel", "Delete"]) {
            let handle = tree.widget_handle::<Button>(node).unwrap();
            assert_eq!(tree.read_widget(&handle, |button| button.text.clone()).unwrap().as_deref(), Some(expected));
        }
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let start = std::time::Instant::now();
        let mut ticker = EngineTicker::new(start);
        ticker.begin_frame_at(start);
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(1080.0, 660.0)), &cx.app.theme, &mut text, None);
        }

        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        let state = domains.resolve_window_mut(WindowId::PRIMARY).unwrap();
        router.sync_focus_scopes(&mut tree, &[*body], state);
        let cancel = tree.widget_id_for_node(actions[0]).unwrap();
        router.request_focus_for_widget(&mut tree, cancel, state);
        let mut bindings = BindingRegistry::new();
        for key_code in [KeyCode::Right, KeyCode::Enter] {
            for event in [
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: std::time::Instant::now(),
                    key_code,
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                FusedInputEvent::KeyUp {
                    window_id: WindowId::PRIMARY,
                    time: std::time::Instant::now(),
                    key_code,
                    physical_key: PhysicalKeyCode::Unknown,
                    reservation: None,
                    modifiers: Modifiers::default(),
                },
            ] {
                router.route_input_event(&mut tree, event, Some(*body), &mut text, None, state, &mut bindings);
            }
        }
        assert_eq!(state.focus_manager.focused(), tree.widget_id_for_node(actions[1]));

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
            let mut frame = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            todo.mount(&mut frame);
        }

        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let (inspected, focused) = (TaskId(1), TaskId(9));

        todo.settle(&mut cx, Intent::Select(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());

        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        let form = todo.mounted.as_ref().unwrap().inspector.as_ref().unwrap().root.clone();

        {
            let mut model = todo.model.borrow_mut();
            assert!(model.edit(inspected, Edit::Estimate(17)));
            assert!(model.edit(focused, Edit::Completed(false)));
            assert!(model.edit(focused, Edit::Estimate(23)));
        }

        todo.settle(&mut cx, Intent::Select(focused));
        flush(&mut todo, &mut cx, &mut tree);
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
        let search = todo.mounted.as_ref().unwrap().toolbar.search_value.writer();
        search.set(title);
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));

        search.set(String::new());
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());

        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert_eq!(todo.model.borrow().draft(inspected), Some(&draft));

        todo.settle(&mut cx, Intent::Select(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());

        todo.settle(&mut cx, Intent::Inspect(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.model.borrow_mut().delete(inspected));
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.inspected.is_none());
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());

        use halcyon::{
            core::{
                app::{EngineTicker, layout_tree},
                event::{InteractionDomains, PointerButton, PointerDevice, PointerId, WindowId},
                event_router::EventRouter,
                layout::Constraints,
                math::{RectF, Size},
                rect_authority::LayoutAuthorityGuard,
                theme::Theme,
                widget_tree::WidgetAccessError,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::binding_registry::BindingRegistry,
        };
        use std::time::{Duration, Instant};

        fn split_handle(todo: &TodoScreen, tree: &WidgetTree) -> WidgetHandle<SplitPane> {
            let region = tree.resolve_widget(&todo.mounted.as_ref().unwrap().task_region).unwrap();
            tree.widget_handle(region).unwrap()
        }

        fn preferences(tree: &WidgetTree, split: &WidgetHandle<SplitPane>) -> halcyon::widgets::split_pane::SplitPaneRatios {
            tree.read_widget(split, SplitPane::preferred_ratios).unwrap().unwrap()
        }

        fn panels(tree: &WidgetTree, split: &WidgetHandle<SplitPane>) -> (RectF, RectF) {
            let (leading, trailing) = tree.read_widget(split, |split| (split.leading, split.trailing)).unwrap();
            (tree.get_rect(leading).unwrap(), tree.get_rect(trailing).unwrap())
        }

        fn seam(tree: &WidgetTree, split: &WidgetHandle<SplitPane>) -> Point {
            let leading = tree.read_widget(split, |split| split.leading).unwrap();
            let rect = tree.get_absolute_paint_rect(leading).unwrap();
            Point::new(rect.right(), rect.y + rect.height * 0.5)
        }

        struct SplitInput {
            text:     FontManagerTextEngine,
            ticker:   EngineTicker,
            start:    Instant,
            frame:    u64,
            router:   EventRouter,
            domains:  InteractionDomains,
            bindings: BindingRegistry,
        }

        impl SplitInput {
            fn layout(&mut self, tree: &mut WidgetTree, root: NodeId, theme: &Theme, width: f32) {
                self.ticker.begin_frame_at(self.start + Duration::from_millis(self.frame * 16));
                self.frame += 1;
                tree.mark_layout_dirty(root);
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(tree, root, Constraints::tight(Size::new(width, 900.0)), theme, &mut self.text, None);
                }
                self.router.sync_focus_scopes(tree, &[root], self.domains.primary_state_mut());
            }

            fn route(&mut self, tree: &mut WidgetTree, root: NodeId, event: FusedInputEvent) {
                self.router
                    .route_input_event(tree, event, Some(root), &mut self.text, None, self.domains.primary_state_mut(), &mut self.bindings);
            }

            fn down(&mut self, tree: &mut WidgetTree, root: NodeId, pos: Point, click_count: u8) {
                self.route(
                    tree,
                    root,
                    FusedInputEvent::PointerDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        click_count,
                    },
                );
            }

            fn up(&mut self, tree: &mut WidgetTree, root: NodeId, pos: Point) {
                self.route(
                    tree,
                    root,
                    FusedInputEvent::PointerUp {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        pos,
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                    },
                );
            }

            fn drag(&mut self, tree: &mut WidgetTree, root: NodeId, split: &WidgetHandle<SplitPane>, delta: f32) -> Point {
                let origin = seam(tree, split);
                let current = Point::new(origin.x + delta, origin.y);
                self.down(tree, root, origin, 1);
                assert_eq!(
                    self.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE),
                    tree.widget_id_for_node(tree.resolve_widget(split).unwrap())
                );
                self.route(
                    tree,
                    root,
                    FusedInputEvent::DragUpdate {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        origin,
                        current,
                        delta: (delta, 0.0),
                        button: PointerButton::Primary,
                    },
                );
                current
            }

            fn escape(&mut self, tree: &mut WidgetTree, root: NodeId) {
                self.route(
                    tree,
                    root,
                    FusedInputEvent::KeyDown {
                        window_id:    WindowId::PRIMARY,
                        time:         Instant::now(),
                        key_code:     KeyCode::Escape,
                        physical_key: PhysicalKeyCode::Unknown,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                        repeat:       false,
                    },
                );
                self.route(
                    tree,
                    root,
                    FusedInputEvent::KeyUp {
                        window_id:    WindowId::PRIMARY,
                        time:         Instant::now(),
                        key_code:     KeyCode::Escape,
                        physical_key: PhysicalKeyCode::Unknown,
                        reservation:  None,
                        modifiers:    Modifiers::default(),
                    },
                );
                assert!(self.domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE).is_none());
            }
        }

        let mount = todo.mounted.as_ref().unwrap();
        let list = mount.tasks.handle().clone();
        let body = mount.tasks.body_node(&tree).unwrap();
        let body_identity = tree.widget_id_for_node(body).unwrap();
        let task_pane = mount.task_pane.clone();
        let retained_draft = todo.model.borrow().draft(focused).unwrap().clone();
        tree.set_flex(tree.children(root)[0], FlexParams::flexible(1.0));
        let start = Instant::now();
        let mut input = SplitInput {
            text: FontManagerTextEngine::new_with_system_ui(),
            ticker: EngineTicker::new(start),
            start,
            frame: 0,
            router: EventRouter::new(),
            domains: InteractionDomains::new(),
            bindings: BindingRegistry::new(),
        };

        todo.settle(&mut cx, Intent::Inspect(focused));
        flush(&mut todo, &mut cx, &mut tree);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        let split = split_handle(&todo, &tree);
        let authored = preferences(&tree, &split);
        assert_eq!((authored.horizontal(), authored.vertical()), (0.634, 0.634));
        let original = panels(&tree, &split);
        let current = input.drag(&mut tree, root, &split, 80.0);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        assert_ne!(panels(&tree, &split), original);
        assert_eq!(preferences(&tree, &split), authored, "a preview is not a settled preference");
        input.up(&mut tree, root, current);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        let settled = preferences(&tree, &split);
        let settled_geometry = panels(&tree, &split);
        assert_ne!(settled.horizontal(), authored.horizontal());
        assert_eq!(settled.vertical(), authored.vertical());
        eprintln!("settled user preference: {settled:?}; panels {settled_geometry:?}");

        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert_eq!(tree.resolve_widget(&split), Err(WidgetAccessError::RetiredMount));
        todo.settle(&mut cx, Intent::Inspect(focused));
        flush(&mut todo, &mut cx, &mut tree);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        let reopened = split_handle(&todo, &tree);
        assert_ne!(reopened, split);
        assert_eq!(preferences(&tree, &reopened), settled);
        assert_eq!(panels(&tree, &reopened), settled_geometry);

        let reset = seam(&tree, &reopened);
        input.down(&mut tree, root, reset, 2);
        input.up(&mut tree, root, reset);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        eprintln!("reopened reset preference: {:?}; panels {:?}", preferences(&tree, &reopened), panels(&tree, &reopened));
        assert_eq!(preferences(&tree, &reopened), authored, "reopening must not replace the authored reset with a saved user preference");
        assert_eq!(panels(&tree, &reopened), original);

        let current = input.drag(&mut tree, root, &reopened, 70.0);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        assert_ne!(panels(&tree, &reopened), original);
        assert_eq!(preferences(&tree, &reopened), authored);
        input.layout(&mut tree, root, &cx.app.theme, 1000.0);
        assert_ne!(panels(&tree, &reopened), original);
        input.escape(&mut tree, root);
        assert_eq!(preferences(&tree, &reopened), authored);
        input.layout(&mut tree, root, &cx.app.theme, 1000.0);
        let constrained = panels(&tree, &reopened);
        assert_eq!(constrained.1.width, 300.0);
        let authored_width = authored.horizontal() * (constrained.0.width + constrained.1.width);
        assert!(authored_width > constrained.0.width, "the restored preference must be constrained by the real trailing minimum");
        eprintln!("cancelled at the real minimum: panels {constrained:?}; authored first-pane share {authored_width}");
        input.up(&mut tree, root, current);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        assert_eq!(panels(&tree, &reopened), original);
        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert_eq!(tree.resolve_widget(&reopened), Err(WidgetAccessError::RetiredMount));
        todo.settle(&mut cx, Intent::Inspect(focused));
        flush(&mut todo, &mut cx, &mut tree);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        let after_cancel = split_handle(&todo, &tree);
        assert_eq!(preferences(&tree, &after_cancel), authored);
        assert_eq!(panels(&tree, &after_cancel), original);
        eprintln!("cancelled narrow-layout preference restored: {:?}; panels {:?}", preferences(&tree, &after_cancel), panels(&tree, &after_cancel));

        let current = input.drag(&mut tree, root, &after_cancel, 100.0);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        assert_ne!(panels(&tree, &after_cancel), original);
        assert_eq!(preferences(&tree, &after_cancel), authored);
        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert_eq!(tree.resolve_widget(&after_cancel), Err(WidgetAccessError::RetiredMount));
        input.up(&mut tree, root, current);
        todo.settle(&mut cx, Intent::Inspect(focused));
        flush(&mut todo, &mut cx, &mut tree);
        input.layout(&mut tree, root, &cx.app.theme, 1600.0);
        let after_unfinished = split_handle(&todo, &tree);
        assert_eq!(preferences(&tree, &after_unfinished), authored);
        assert_eq!(panels(&tree, &after_unfinished), original);
        eprintln!("unfinished gesture excluded: {:?}; panels {:?}", preferences(&tree, &after_unfinished), panels(&tree, &after_unfinished));
        assert!(
            input
                .domains
                .primary_state()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );

        let mount = todo.mounted.as_ref().unwrap();
        assert_eq!(mount.tasks.handle(), &list);
        assert_eq!(mount.tasks.body_node(&tree).unwrap(), body);
        assert_eq!(tree.widget_id_for_node(body), Some(body_identity));
        assert_eq!(mount.task_pane, task_pane);
        assert!(tree.resolve_widget(&list).is_ok());
        assert!(tree.resolve_widget(&task_pane).is_ok());
        assert_eq!(todo.model.borrow().draft(focused), Some(&retained_draft));
        todo.settle(&mut cx, Intent::ClearCurrent);
        flush(&mut todo, &mut cx, &mut tree);
        assert!(todo.mounted.as_ref().unwrap().inspector.is_none());
        assert_eq!(todo.model.borrow().draft(focused), Some(&retained_draft));
    }
}
