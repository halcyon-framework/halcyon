use super::super::model::{Planner, ProjectId, SortField, Task, TaskId};
use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        composition::{build, flex, modal_frame, widget},
        event::FusedInputEvent,
        icon::IconId,
        layout::{Alignment, FlexParams},
        math::Point,
        widget_tree::WidgetHandle,
    },
    model::{
        context_menu::{Anchor, ContextMenuHandle, context_menu_handle},
        dialog::DialogHandle,
        dropdown_menu::{DropdownMenuHandle, SelectionSink, dropdown_menu_handle},
        form_binder::{FormBinder, ValueSlot},
        menu_item::{MenuItem, MenuItemId},
        selection_resolver::{CommittedValue, OptionId},
    },
    prelude::{Button, Flex, Label, TextField},
    runtime::actions::{ActionDefinition, ActionExposure, ActionId, ActionKey, ActionProviderId, ActionRequest, ActionSchema, ActionSubject, ActionTarget},
    widgets::{
        combo_box::ComboBox,
        context_menu::ContextMenuScreen,
        dialog::{Dialog, DialogButton, DialogConfig},
        dropdown_menu::DropdownMenu,
        fixed_spacer::FixedSpacer,
        tabular_view::intents::SortDirection,
    },
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

#[derive(Clone)]
pub(super) enum MenuCommand {
    Tasks(TaskCommand, TaskTargets),
    Sort(SortField, SortDirection),
    Theme(ThemeChoice),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ThemeChoice {
    Light,
    Dark,
    System,
}

impl ThemeChoice {
    pub(super) fn selected(app: &halcyon::core::app::AppContext) -> Self {
        if app.is_system_theme() {
            Self::System
        } else if app.theme.is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum TaskCommand {
    Duplicate,
    SetCompleted(bool),
    Delete,
}

pub(super) const NEW_TASK: ActionKey<()> = ActionKey::unit(ActionId(3101));
pub(super) const DUPLICATE: ActionKey<()> = ActionKey::unit(ActionId(3102));
pub(super) const SET_COMPLETED: ActionKey<bool> = ActionKey::parameterized(
    ActionId(3103),
    ActionSchema {
        name:    "todo.set-completed",
        version: 1,
    },
);
pub(super) const DELETE: ActionKey<()> = ActionKey::unit(ActionId(3104));
pub(super) const APPLY: ActionKey<()> = ActionKey::unit(ActionId(3105));
pub(super) const CANCEL: ActionKey<()> = ActionKey::unit(ActionId(3106));

pub(super) static TASK_ACTIONS: [ActionDefinition; 6] = [
    NEW_TASK.definition("todo.new-task", "New task", "Open the new task form", "TODO"),
    DUPLICATE.definition("todo.duplicate", "Duplicate", "Duplicate the qualified tasks", "TODO"),
    SET_COMPLETED.definition("todo.set-completed", "Mark completed", "Set committed task completion", "TODO"),
    DELETE.definition("todo.delete", "Delete", "Review and confirm deletion of the qualified tasks", "TODO"),
    APPLY.definition("todo.apply", "Apply", "Validate and apply the inspected task's draft", "TODO"),
    CANCEL.definition("todo.cancel", "Cancel", "Discard the inspected task's draft", "TODO"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TaskActionSubject {
    Focused(TaskId),
    Captured { ids: Arc<[TaskId]>, completed: Arc<[bool]> },
    Inspected(TaskId),
}

impl TaskActionSubject {
    pub(super) fn captured(tasks: &[&Task]) -> Self {
        Self::Captured {
            ids:       tasks.iter().map(|task| task.id).collect(),
            completed: tasks.iter().map(|task| task.completed).collect(),
        }
    }

    pub(super) fn admitted(&self, planner: &Planner, inspected: Option<TaskId>) -> bool {
        match self {
            Self::Focused(id) => planner.current() == Some(*id) && planner.task(*id).is_some(),
            Self::Captured { ids, completed } => {
                !ids.is_empty()
                    && ids.len() == completed.len()
                    && ids
                        .iter()
                        .zip(completed.iter())
                        .all(|(&id, &completed)| planner.task(id).is_some_and(|task| task.completed == completed))
            }
            Self::Inspected(id) => inspected == Some(*id) && planner.contains_visible(*id),
        }
    }

    pub(super) fn targets(&self) -> Option<TaskTargets> {
        match self {
            Self::Focused(id) => Some(TaskTargets::Focused(*id)),
            Self::Captured { ids, .. } => Some(TaskTargets::Context(Rc::from(ids.as_ref()))),
            Self::Inspected(_) => None,
        }
    }
}

impl TaskCommand {
    fn request(self) -> ActionRequest {
        match self {
            Self::Duplicate => DUPLICATE.request(()),
            Self::SetCompleted(value) => SET_COMPLETED.request(value),
            Self::Delete => DELETE.request(()),
        }
    }

    pub(super) fn from_request(request: &ActionRequest) -> Option<Self> {
        if DUPLICATE.arguments(request).is_some() {
            Some(Self::Duplicate)
        } else if let Some(&value) = SET_COMPLETED.arguments(request) {
            Some(Self::SetCompleted(value))
        } else if DELETE.arguments(request).is_some() {
            Some(Self::Delete)
        } else {
            None
        }
    }
}

#[derive(Clone)]
pub(super) enum TaskTargets {
    Focused(TaskId),
    Context(Rc<[TaskId]>),
}

impl TaskTargets {
    pub(super) fn ids(&self) -> &[TaskId] {
        match self {
            Self::Focused(id) => std::slice::from_ref(id),
            Self::Context(ids) => ids,
        }
    }

    pub(super) fn admitted(&self, planner: &Planner) -> bool {
        self.ids().iter().all(|&id| planner.task(id).is_some())
    }
}

fn task_commands(all_completed: bool, title: Option<&str>) -> [(MenuItemId, String, TaskCommand); 3] {
    let label = |verb: &str| match title {
        Some(title) => format!("{verb} “{title}”"),
        None => verb.into(),
    };
    let completion = if all_completed { "Reopen" } else { "Mark completed" };

    [
        (100, label("Duplicate"), TaskCommand::Duplicate),
        (101, label(completion), TaskCommand::SetCompleted(!all_completed)),
        (102, label("Delete"), TaskCommand::Delete),
    ]
}

fn action(id: MenuItemId, label: String) -> MenuItem {
    MenuItem::ActionRow {
        id,
        label,
        icon: None,
        shortcut: None,
        disabled: false,
        submenu: None,
    }
}

pub(super) struct TaskContextMenu {
    anchor: TaskId,
    target: TaskActionSubject,
    handle: ContextMenuHandle,
}

impl TaskContextMenu {
    pub(super) fn open(cx: &mut ScreenContext<'_>, anchor: TaskId, point: Point, tasks: &[&Task]) -> Option<Self> {
        let provider = cx.action_provider()?;
        let (handle, _) = context_menu_handle();
        let target = TaskActionSubject::captured(tasks);
        let policy = ActionTarget::explicit(provider, ActionSubject::new(target.clone()));
        let entries = task_commands(tasks.iter().all(|task| task.completed), None);
        let bindings = entries
            .iter()
            .map(|(id, _, command)| (*id, ActionExposure::new(command.request(), policy.clone())))
            .collect();
        let items = entries.into_iter().map(|(id, label, _)| action(id, label)).collect();

        handle.borrow_mut().show_actions(Anchor::Point(point), items, bindings).ok()?;
        cx.nav_open_modal(Box::new(ContextMenuScreen::new(Rc::clone(&handle))));

        Some(Self { anchor, target, handle })
    }

    pub(super) fn is_current(&self, planner: &Planner) -> bool {
        self.target.admitted(planner, None)
    }

    pub(super) fn is_open(&self) -> bool {
        self.handle.borrow().is_open()
    }

    pub(super) fn open_target(&self) -> Option<TaskId> {
        self.is_open().then_some(self.anchor)
    }

    pub(super) fn dismiss(&self) {
        self.handle.borrow_mut().dismiss();
    }
}

pub(super) struct PlannerMenu {
    commands:  Vec<(MenuItemId, MenuCommand)>,
    handle:    DropdownMenuHandle,
    selection: SelectionSink,
    prepared:  Option<MenuFacts>,
}

#[derive(PartialEq, Eq)]
enum MenuFacts {
    Task(Option<(TaskId, bool, Option<String>)>),
    Sort(SortField, SortDirection),
    Theme(ThemeChoice),
}

impl PlannerMenu {
    pub(super) fn new() -> Self {
        let (handle, selection) = dropdown_menu_handle();

        Self {
            commands: Vec::new(),
            handle,
            selection,
            prepared: None,
        }
    }

    pub(super) fn trigger(&self, caption: &str, disabled: bool) -> DropdownMenu {
        let mut trigger = DropdownMenu::new(Rc::clone(&self.handle), caption).with_sdf_trigger();
        trigger.set_disabled(disabled);

        trigger
    }

    pub(super) fn prepare_task(&mut self, task: Option<&Task>, multiple: bool) -> Option<Vec<MenuItem>> {
        if task.is_none() {
            self.handle.borrow_mut().dismiss();
        }

        let facts = MenuFacts::Task(task.map(|task| (task.id, task.completed, multiple.then(|| task.title.clone()))));
        if self.handle.borrow().is_open() || self.prepared.as_ref() == Some(&facts) {
            return None;
        }

        self.prepared = Some(facts);
        let Some(task) = task else {
            self.commands.clear();
            return Some(Vec::new());
        };

        let commands = task_commands(task.completed, multiple.then_some(task.title.as_str()))
            .map(|(id, label, command)| (id, label, MenuCommand::Tasks(command, TaskTargets::Focused(task.id))));

        Some(self.prepare(&[&commands]))
    }

    pub(super) fn action_bindings(&self, provider: &ActionProviderId) -> Vec<(MenuItemId, ActionExposure)> {
        self.commands
            .iter()
            .filter_map(|(id, command)| {
                let MenuCommand::Tasks(command, TaskTargets::Focused(task)) = command else {
                    return None;
                };

                let policy = ActionTarget::explicit(provider.clone(), ActionSubject::new(TaskActionSubject::Focused(*task)));
                Some((*id, ActionExposure::new(command.request(), policy)))
            })
            .collect()
    }

    pub(super) fn prepare_sort(&mut self, field: SortField, direction: SortDirection) -> Option<Vec<MenuItem>> {
        let facts = MenuFacts::Sort(field, direction);
        if self.handle.borrow().is_open() || self.prepared.as_ref() == Some(&facts) {
            return None;
        }

        self.prepared = Some(facts);
        let fields = SortField::ALL
            .into_iter()
            .enumerate()
            .map(|(index, choice)| (200 + index as MenuItemId, choice.name().into(), MenuCommand::Sort(choice, direction)))
            .collect::<Vec<_>>();

        let directions = [("Ascending", SortDirection::Ascending), ("Descending", SortDirection::Descending)]
            .into_iter()
            .enumerate()
            .map(|(index, (label, choice))| (210 + index as MenuItemId, label.into(), MenuCommand::Sort(field, choice)))
            .collect::<Vec<_>>();

        let mut items = self.prepare(&[&fields, &directions]);
        for item in &mut items {
            if let MenuItem::ActionRow { id, icon, .. } = item {
                let current = fields
                    .iter()
                    .any(|(key, _, command)| *key == *id && matches!(command, MenuCommand::Sort(choice, _) if *choice == field))
                    || directions
                        .iter()
                        .any(|(key, _, command)| *key == *id && matches!(command, MenuCommand::Sort(_, choice) if *choice == direction));
                *icon = current.then_some(IconId::CHECK);
            }
        }

        let split = fields.len();
        let directions = items.split_off(split + 1);
        items.truncate(split);

        let combined = SortField::ALL
            .into_iter()
            .enumerate()
            .map(|(field_index, choice)| {
                let leaves = [("Ascending", SortDirection::Ascending), ("Descending", SortDirection::Descending)]
                    .into_iter()
                    .enumerate()
                    .map(|(direction_index, (label, order))| {
                        let id = 240 + (field_index * 2 + direction_index) as MenuItemId;
                        self.commands.push((id, MenuCommand::Sort(choice, order)));

                        MenuItem::ActionRow {
                            id,
                            label: label.into(),
                            icon: (choice == field && order == direction).then_some(IconId::CHECK),
                            shortcut: None,
                            disabled: false,
                            submenu: None,
                        }
                    })
                    .collect();

                MenuItem::ActionRow {
                    id:       230 + field_index as MenuItemId,
                    label:    choice.name().into(),
                    icon:     None,
                    shortcut: None,
                    disabled: false,
                    submenu:  Some(leaves),
                }
            })
            .collect();

        Some(vec![
            MenuItem::ActionRow {
                id:       220,
                label:    "Sort by".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  Some(items),
            },
            MenuItem::ActionRow {
                id:       221,
                label:    "Direction".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  Some(directions),
            },
            MenuItem::ActionRow {
                id:       222,
                label:    "Field and direction".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  Some(combined),
            },
        ])
    }

    pub(super) fn prepare_theme(&mut self, selected: ThemeChoice) -> Option<Vec<MenuItem>> {
        let facts = MenuFacts::Theme(selected);
        if self.handle.borrow().is_open() || self.prepared.as_ref() == Some(&facts) {
            return None;
        }

        self.prepared = Some(facts);
        let choices = [
            (300, "Light".into(), MenuCommand::Theme(ThemeChoice::Light)),
            (301, "Dark".into(), MenuCommand::Theme(ThemeChoice::Dark)),
            (302, "System".into(), MenuCommand::Theme(ThemeChoice::System)),
        ];

        let mut items = self.prepare(&[&choices]);
        for item in &mut items {
            if let MenuItem::ActionRow { id, icon, .. } = item {
                let current = match selected {
                    ThemeChoice::Light => 300,
                    ThemeChoice::Dark => 301,
                    ThemeChoice::System => 302,
                };
                *icon = (*id == current).then_some(IconId::CHECK);
            }
        }

        Some(items)
    }

    fn prepare(&mut self, groups: &[&[(MenuItemId, String, MenuCommand)]]) -> Vec<MenuItem> {
        let mut items = Vec::new();
        self.commands.clear();

        for group in groups {
            if !items.is_empty() {
                items.push(MenuItem::Separator);
            }
            for (id, label, command) in *group {
                items.push(action(*id, label.clone()));
                self.commands.push((*id, command.clone()));
            }
        }

        items
    }

    pub(super) fn result(&self) -> Option<MenuCommand> {
        let selected = self.selection.take()?;
        self.commands.iter().find_map(|(id, command)| (*id == selected).then(|| command.clone()))
    }

    pub(super) fn dismiss(&mut self) {
        self.handle.borrow_mut().dismiss();
        self.selection.take();
        self.commands.clear();
        self.prepared = None;
    }
}

pub(super) fn confirm_delete(cx: &mut ScreenContext<'_>, label: String, multiple: bool) -> DialogHandle {
    let handle = DialogHandle::new();

    let dialog = Dialog::new(
        DialogConfig {
            title:                    if multiple { "Delete tasks?" } else { "Delete task?" }.into(),
            body:                     format!("Delete {label} from this planner?"),
            buttons:                  vec![
                DialogButton {
                    label:      "Cancel".into(),
                    key:        "cancel".into(),
                    is_default: true,
                    is_cancel:  true,
                },
                DialogButton {
                    label:      "Delete".into(),
                    key:        "delete".into(),
                    is_default: false,
                    is_cancel:  false,
                },
            ],
            dismiss_on_escape:        true,
            dismiss_on_outside_click: true,
        },
        handle.clone(),
    )
    .with_header_icon(IconId::TRASH)
    // NOTE: This adjacent configuration declares exactly one immutable "delete" key.
    .with_destructive_button("delete")
    .expect("TODO delete confirmation appearance");
    cx.nav_open_modal(Box::new(dialog));

    handle
}

#[derive(Clone, Copy)]
enum FormAction {
    Create,
    Cancel,
}

struct NewTaskFields {
    name:  WidgetHandle<TextField>,
    error: WidgetHandle<Label>,
}

struct NewTaskForm {
    fields:  NewTaskFields,
    binder:  FormBinder,
    name:    ValueSlot<String>,
    project: ValueSlot<ProjectId>,
}

pub(super) struct NewTask {
    rebuild:    bool,
    model:      Rc<RefCell<Planner>>,
    name:       String,
    project:    ProjectId,
    form:       Option<NewTaskForm>,
    action:     Rc<Cell<Option<FormAction>>>,
    on_created: Box<dyn Fn(bool)>,
}

impl NewTask {
    pub(super) fn new(model: Rc<RefCell<Planner>>, on_created: impl Fn(bool) + 'static) -> Self {
        let project = model.borrow().filters().project.default_project();

        Self {
            rebuild: true,
            model,
            name: String::new(),
            project,
            form: None,
            action: Rc::new(Cell::new(None)),
            on_created: Box::new(on_created),
        }
    }
}

impl Screen for NewTask {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        // Deliberate reconstruction starts fresh Name text, as before, without
        // re-entering Capture. Project remains application-owned across rebuilds.
        self.name.clear();

        let binder = FormBinder::new();
        let name_value: ValueSlot<String> = binder.slot();
        let project_value: ValueSlot<ProjectId> = binder.slot();

        let name_writer = name_value.writer();
        let mut name = TextField::new().with_placeholder("Enter a task name").with_text(&self.name);
        name.set_on_change(move |text| name_writer.set(text.to_owned()));

        let project_writer = project_value.writer();
        let mut project = ComboBox::simple(ProjectId::ALL.map(|id| id.name().into()).to_vec());
        project.set_text_input_enabled(false);
        project
            .set_display_selection(Some(OptionId::from_raw(self.project as u64)), self.project.name().into())
            .expect("initial project is a leaf option");
        project.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(project) = ProjectId::ALL.get(id.raw() as usize)
            {
                project_writer.set(*project);
            }
        });

        let error_color = cx.app.theme.colors.semantic.error;
        let action = Rc::clone(&self.action);

        let fields = cx
            .mount(
                modal_frame(
                    "New task",
                    flex(
                        Flex::column().with_align_items(Alignment::Stretch).with_spacing(16.0),
                        build(|form| {
                            let fields = form.mount(flex(
                                Flex::column().with_align_items(Alignment::Stretch).with_spacing(8.0),
                                build(|fields| {
                                    let ((), name) = fields.mount(flex(
                                        Flex::column().with_align_items(Alignment::Stretch).with_spacing(4.0),
                                        (widget(Label::new("Task name")), widget(name).capture()),
                                    ))?;

                                    fields.mount(flex(
                                        Flex::column().with_align_items(Alignment::Stretch).with_spacing(4.0),
                                        (widget(Label::new("Project")), widget(project)),
                                    ))?;

                                    let error = fields.mount(
                                        widget(Label::new("").with_size(12.0).with_color(error_color))
                                            .with_flex(FlexParams::fixed(18.0))
                                            .capture(),
                                    )?;

                                    Ok(NewTaskFields { name, error })
                                }),
                            ))?;

                            form.mount(flex(
                                Flex::row().with_align_items(Alignment::Center).with_spacing(8.0),
                                build(|buttons| {
                                    buttons.mount(widget(FixedSpacer::horizontal(0.0)).with_flex(FlexParams::flexible(1.0)))?;

                                    for (title, next) in [("Cancel", FormAction::Cancel), ("Create", FormAction::Create)] {
                                        let action = Rc::clone(&action);
                                        buttons.mount(widget(Button::with_text(title).on_click(move || action.set(Some(next)))))?;
                                    }

                                    Ok(())
                                }),
                            ))?;

                            Ok(fields)
                        }),
                    ),
                )
                .with_header_icon(IconId::PLUS),
            )
            .expect("TODO new-task form");

        let tree = &mut *cx.tree;
        if self.form.is_none() {
            let name = tree.resolve_widget(&fields.name).expect("new task initial focus");
            tree.defer_focus_sequence([name]);
        }

        self.form = Some(NewTaskForm {
            fields,
            binder,
            name: name_value,
            project: project_value,
        });
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(form) = &mut self.form else { return };

        let (mut name, mut project) = (None, None);

        // NOTE: Name and Project slots are created by this form's binder and replaced with the modal mount.
        form.binder.bind(cx, |values| {
            name = values.take(&form.name).expect("new-task name slot");
            project = values.take(&form.project).expect("new-task project slot");
        });

        if let Some(name) = name {
            self.name = name;
        }
        if let Some(project) = project {
            self.project = project;
        }

        // Values settle before either command. Release the model before emitting
        // the created result, opening navigation, or projecting validation text.
        match self.action.take() {
            Some(FormAction::Create) => {
                let result = {
                    let mut model = self.model.borrow_mut();
                    model.create(self.name.clone(), self.project).map(|id| model.contains_visible(id))
                };

                match result {
                    Ok(visible) => {
                        (self.on_created)(visible);
                        cx.nav_close_modal();
                    }
                    Err(error) => {
                        if let Some(tree) = cx.tree.as_deref_mut() {
                            tree.update_widget(&form.fields.error, |label, effects| {
                                if label.text != error {
                                    label.set_text(error);
                                    effects.invalidate_layout();
                                }
                            })
                            .expect("current new-task validation caption");
                        }
                    }
                }
            }
            Some(FormAction::Cancel) => cx.nav_close_modal(),
            None => {}
        }
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::core::math::RectF;

    #[test]
    fn new_task_typed_values_settle_before_commands_and_do_not_cross_mounts() {
        use halcyon::core::{
            app::{AppContext, ModalStack, NavCommand, ScreenStack},
            widget_tree::WidgetTree,
        };

        let model = Rc::new(RefCell::new(Planner::new(chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap())));
        let initial = model.borrow().counts().total;
        let created = Rc::new(Cell::new(0));
        let notifications = Rc::clone(&created);
        let mut modal = NewTask::new(Rc::clone(&model), move |_| notifications.set(notifications.get() + 1));
        let mut app = AppContext::new(super::super::super::todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);

        modal.mount(&mut ScreenFrameContext {
            app:         &mut app,
            tree:        &mut tree,
            parent_node: root,
        });
        let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree));

        modal.action.set(Some(FormAction::Create));
        modal.flush_pending_actions(&mut cx);
        assert_eq!(model.borrow().counts().total, initial);
        assert_eq!(created.get(), 0);
        assert!(
            !cx.tree
                .as_deref()
                .unwrap()
                .read_widget(&modal.form.as_ref().unwrap().fields.error, |error| error.text.is_empty())
                .unwrap()
        );

        let form = modal.form.as_ref().unwrap();
        form.name.writer().set("Settled new task".into());
        form.project.writer().set(ProjectId::Graphics);
        modal.action.set(Some(FormAction::Create));
        modal.flush_pending_actions(&mut cx);
        assert_eq!(model.borrow().counts().total, initial + 1);
        assert_eq!(created.get(), 1);

        let created_task = {
            let planner = model.borrow();
            planner
                .ordered_ids(&[])
                .into_iter()
                .find_map(|id| planner.task(id).filter(|task| task.title == "Settled new task").cloned())
                .unwrap()
        };
        assert_eq!(created_task.project, ProjectId::Graphics);

        modal.flush_pending_actions(&mut cx);
        assert_eq!(model.borrow().counts().total, initial + 1);
        assert_eq!(created.get(), 1);
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::CloseModal]));

        let predecessor = modal.form.as_ref().unwrap();
        let old_name = predecessor.name.writer();
        let old_project = predecessor.project.writer();
        let old_handle = predecessor.fields.name.clone();
        let tree = cx.tree.as_deref_mut().unwrap();
        for child in tree.children(root).to_vec() {
            tree.remove_node(child);
        }
        let mut replacement = NewTask::new(Rc::clone(&model), |_| {});
        replacement.mount(&mut ScreenFrameContext {
            app: cx.app,
            tree,
            parent_node: root,
        });

        old_name.set("Retired new task".into());
        old_project.set(ProjectId::Portfolio);
        replacement.flush_pending_actions(&mut cx);
        assert_eq!(replacement.name, "", "retired receiver is refused before domain validation");
        assert_eq!(replacement.project, ProjectId::Home);
        assert!(cx.tree.as_deref().unwrap().resolve_widget(&old_handle).is_err());

        replacement.form.as_ref().unwrap().name.writer().set("Canceled new task".into());
        replacement.action.set(Some(FormAction::Cancel));
        replacement.flush_pending_actions(&mut cx);
        replacement.flush_pending_actions(&mut cx);
        assert_eq!(model.borrow().counts().total, initial + 1);
        assert!(matches!(cx.app.take_nav_queue().as_slice(), [NavCommand::CloseModal]));
    }

    #[test]
    fn theme_menu_marks_selected_policy_independently_of_the_palette() {
        use super::super::super::todo_theme;
        use halcyon::core::app::AppContext;

        let mut app = AppContext::new(todo_theme(false));
        let mut menu = PlannerMenu::new();

        for (choice, id) in [(ThemeChoice::Light, 300), (ThemeChoice::Dark, 301), (ThemeChoice::System, 302)] {
            match choice {
                ThemeChoice::Light => app.set_theme(todo_theme(false)),
                ThemeChoice::Dark => app.set_theme(todo_theme(true)),
                ThemeChoice::System => app.follow_system_theme(todo_theme(false), todo_theme(true)),
            }

            assert!(choice == ThemeChoice::selected(&app));
            let items = menu.prepare_theme(ThemeChoice::selected(&app)).unwrap();
            let labels = items
                .iter()
                .filter_map(|item| if let MenuItem::ActionRow { label, .. } = item { Some(label.as_str()) } else { None })
                .collect::<Vec<_>>();
            assert_eq!(labels, ["Light", "Dark", "System"]);

            let marked = items
                .iter()
                .filter_map(|item| {
                    if let MenuItem::ActionRow {
                        id, icon: Some(IconId::CHECK), ..
                    } = item
                    {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(marked, [id]);
            if choice == ThemeChoice::System {
                assert!(app.theme.is_dark(), "unknown host retains the existing class while System alone is marked");
            }

            menu.handle.borrow_mut().show(RectF::new(0.0, 0.0, 30.0, 30.0), items);
            menu.handle.borrow_mut().select(id);
            assert!(matches!(menu.result(), Some(MenuCommand::Theme(actual)) if actual == choice));
            assert!(menu.result().is_none());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn new_task_opens_with_name_ready_for_typing() {
        use super::super::super::{TodoScreen, todo_theme};
        use halcyon::{
            core::{
                app::{UiThreadConfig, spawn_ui_thread},
                event::{Modifiers, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
                layout::Constraints,
                math::{Point, Size},
                scene::{SceneNode, SceneSwapchain},
                widget_tree::WidgetTree,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
            runtime::actions::{ActionClaim, ActionOutcome},
        };
        use std::{
            collections::VecDeque,
            sync::{Arc, mpsc},
            time::{Duration, Instant},
        };

        const FIRST_NAME: &str = "Captured task name";
        const REOPENED_NAME: &str = "Reopened task name";

        fn caption(nodes: &[SceneNode], label: &str) -> Option<Point> {
            nodes.iter().find_map(|node| match node {
                SceneNode::Text(text) if text.text == label => Some(text.position),
                SceneNode::RetainedFragment(node) => caption(&node.children, label),
                SceneNode::Clip(node) => caption(&node.children, label),
                SceneNode::Layer(node) => caption(&node.children, label),
                SceneNode::Scroll(node) => caption(&node.children, label).map(|point| Point::new(point.x - node.offset.0, point.y - node.offset.1)),
                _ => None,
            })
        }

        struct SceneWatch {
            label:      &'static str,
            modal_open: bool,
            button:     Option<&'static str>,
        }

        struct ObservedTodo {
            todo:    TodoScreen,
            scenes:  Arc<SceneSwapchain>,
            pending: VecDeque<SceneWatch>,
            ready:   mpsc::Sender<(&'static str, Point)>,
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

            fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
                self.todo.on_enter(cx);
            }

            fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
                self.todo.mount(cx);
            }

            fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
                self.todo.on_leave(cx);
            }

            fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
                self.todo.handle_input(event, cx)
            }

            fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
                self.todo.flush_pending_actions(cx);

                let (Some(watch), Some(frame)) = (self.pending.front(), self.scenes.latest()) else {
                    return;
                };

                let nodes = &frame.scene.root;
                // Observe published scenes on the UI thread after ordinary routing.
                // An open scene was published after its deferred focus was settled.
                if watch.modal_open != caption(nodes, "Create").is_some() || caption(nodes, watch.label).is_none() {
                    return;
                }
                let Some(point) = caption(nodes, watch.button.unwrap_or(watch.label)) else {
                    return;
                };

                let watch = self.pending.pop_front().unwrap();
                if watch.label == FIRST_NAME {
                    cx.request_modal_rebuild();
                }

                let _ = self.ready.send((watch.label, point));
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

        let scenes = SceneSwapchain::new();
        let (input, events) = mpsc::channel();
        let (ready, observed) = mpsc::channel();
        let mut config =
            UiThreadConfig::new(todo_theme(false), Box::new(FontManagerTextEngine::new_with_system_ui()), Constraints::tight(Size::new(1080.0, 660.0)));
        let observed_scenes = Arc::clone(&scenes);

        config.initial_screen = Some(Box::new(move || {
            let pending = [
                ("New task", false, None),
                ("Enter a task name", true, None),
                (FIRST_NAME, true, None),
                ("Enter a task name", true, Some("Create")),
                ("Enter a task name.", true, Some("Cancel")),
                ("New task", false, None),
                ("Enter a task name", true, None),
                (REOPENED_NAME, true, None),
            ]
            .into_iter()
            .map(|(label, modal_open, button)| SceneWatch { label, modal_open, button })
            .collect();

            Box::new(ObservedTodo {
                todo: TodoScreen::new(),
                scenes: observed_scenes,
                pending,
                ready,
            })
        }));

        let worker = spawn_ui_thread(
            config,
            || {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::column()), None, 0);
                (tree, root)
            },
            events,
            scenes,
        );

        let wait_for = |label| {
            let (actual, point) = observed
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|error| panic!("expected TODO scene caption {label:?}: {error}"));
            assert_eq!(actual, label);

            point
        };

        let click = |button: Point| {
            let position = Point::new(button.x + 4.0, button.y + 6.0);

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

        let type_name = |name: &str| {
            input
                .send(RawInputEvent::TextInput {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    text:      name.into(),
                    modifiers: Modifiers::default(),
                })
                .unwrap();
        };

        click(wait_for("New task"));
        wait_for("Enter a task name");
        type_name(FIRST_NAME);
        wait_for(FIRST_NAME);

        // Rebuilding the same modal must leave its new Name field out of Capture.
        // The actual Create action validates an empty name after the refused text.
        let create = wait_for("Enter a task name");
        type_name("Unexpected capture after rebuild");
        click(create);
        click(wait_for("Enter a task name."));

        click(wait_for("New task"));
        wait_for("Enter a task name");
        type_name(REOPENED_NAME);
        wait_for(REOPENED_NAME);

        drop(input);
        worker.join().unwrap();
    }

    #[test]
    fn dropdown_task_commands_capture_identity_and_emit_once() {
        let planner = Planner::new(chrono::NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        let mut menu = PlannerMenu::new();
        let task = planner.task(TaskId(11)).unwrap();
        let items = menu.prepare_task(Some(task), true).unwrap();

        assert!(items.iter().all(|item| matches!(item,
            MenuItem::ActionRow { label, .. } if label.contains(&task.title)
        )));

        menu.handle.borrow_mut().show(RectF::new(10.0, 10.0, 80.0, 28.0), items);
        assert!(menu.prepare_task(planner.task(TaskId(16)), true).is_none());
        menu.handle.borrow_mut().select(100);
        assert!(matches!(menu.result(), Some(MenuCommand::Tasks(TaskCommand::Duplicate, TaskTargets::Focused(TaskId(11))))));
        assert!(menu.result().is_none());

        menu.prepare_task(None, false);
        assert!(!menu.handle.borrow().is_open());
        assert!(menu.commands.is_empty());
    }

    #[test]
    fn dropdown_sort_uses_confirmed_facts_and_a_separate_sink() {
        let mut task_menu = PlannerMenu::new();
        let mut sort_menu = PlannerMenu::new();
        let items = sort_menu.prepare_sort(SortField::Due, SortDirection::Ascending).unwrap();

        assert_eq!(items.len(), 3);

        let current = items
            .iter()
            .flat_map(|item| match item {
                MenuItem::ActionRow { submenu: Some(children), .. } => children.as_slice(),
                _ => &[],
            })
            .filter_map(|item| match item {
                MenuItem::ActionRow {
                    id, icon: Some(IconId::CHECK), ..
                } => Some(*id),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(current, [202, 210]);

        sort_menu.handle.borrow_mut().show(RectF::new(10.0, 10.0, 64.0, 28.0), items);
        assert!(sort_menu.prepare_sort(SortField::Priority, SortDirection::Descending).is_none());
        sort_menu.handle.borrow_mut().surface_mut().activate_index(1);
        assert!(sort_menu.result().is_none(), "a navigation branch is not a sort command");

        sort_menu.handle.borrow_mut().select(211);
        assert!(matches!(sort_menu.result(), Some(MenuCommand::Sort(SortField::Due, SortDirection::Descending))));
        assert!(task_menu.result().is_none());
        task_menu.dismiss();
        assert!(sort_menu.result().is_none());
    }

    #[test]
    fn dropdown_sort_third_level_keeps_ids_marks_confirmed_pair_and_emits_once() {
        use super::super::super::views::tasks::{mount_task_list, sort_key};
        use halcyon::{
            core::widget_tree::WidgetTree,
            widgets::{list_view::ListView, tabular_view::data_adapter::SortOperation},
        };

        fn collect(items: &[MenuItem], ids: &mut Vec<MenuItemId>, checked: &mut Vec<MenuItemId>) {
            for item in items {
                if let MenuItem::ActionRow { id, icon, submenu, .. } = item {
                    ids.push(*id);
                    if *icon == Some(IconId::CHECK) {
                        checked.push(*id);
                    }
                    if let Some(children) = submenu {
                        collect(children, ids, checked);
                    }
                }
            }
        }

        for (field_index, field) in SortField::ALL.into_iter().enumerate() {
            for (direction_index, direction) in [SortDirection::Ascending, SortDirection::Descending].into_iter().enumerate() {
                let mut menu = PlannerMenu::new();
                let items = menu.prepare_sort(SortField::Due, SortDirection::Ascending).unwrap();
                let mut ids = Vec::new();
                let mut checked = Vec::new();

                collect(&items, &mut ids, &mut checked);
                let count = ids.len();
                ids.sort_unstable();
                ids.dedup();

                assert_eq!(ids.len(), count, "stable branch/leaf identities are disjoint");
                assert_eq!(checked, [202, 210, 244]);

                menu.handle.borrow_mut().show(RectF::new(10.0, 10.0, 64.0, 28.0), items);
                menu.handle.borrow_mut().surface_mut().activate_index(2);
                assert!(menu.result().is_none());
                for _ in 0..field_index {
                    menu.handle.borrow_mut().surface_mut().navigate_highlight(true);
                }
                menu.handle.borrow_mut().surface_mut().select_highlighted();
                assert!(menu.result().is_none());
                for _ in 0..direction_index {
                    menu.handle.borrow_mut().surface_mut().navigate_highlight(true);
                }
                menu.handle.borrow_mut().surface_mut().select_highlighted();
                let Some(MenuCommand::Sort(actual_field, actual_direction)) = menu.result() else {
                    panic!("third-level leaf must emit its typed sort command");
                };
                assert_eq!((actual_field, actual_direction), (field, direction));

                let model = Rc::new(RefCell::new(Planner::new(chrono::NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::column()), None, 0);
                let list = mount_task_list(&mut tree, root, model, |_| {}, |_| {}, |_, _| {}, |_, _, _| {});
                let _ = tree
                    .update_widget(list.handle(), |list, _| {
                        list.request_sort(SortOperation::SetDirection {
                            key:       sort_key(actual_field),
                            direction: actual_direction,
                            additive:  false,
                        })
                    })
                    .unwrap();

                let confirmed = tree
                    .read_widget(list.handle(), ListView::applied_sort)
                    .unwrap()
                    .expect("actual task provider confirms the command");
                assert_eq!(confirmed.spec.terms.len(), 1);
                assert_eq!(confirmed.spec.terms[0].key, sort_key(field));
                assert_eq!(confirmed.spec.terms[0].direction, direction);
                assert!(menu.result().is_none());
                assert!(!menu.handle.borrow().is_open());
                assert!(ids.contains(&(240 + (field_index * 2 + direction_index) as MenuItemId)));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn new_task_ordinary_buttons_follow_theme_without_replacing_form_or_losing_draft_focus() {
        use halcyon::{
            core::{
                app::{UiThreadConfig, spawn_ui_thread},
                appearance::{AppearanceConfigurationOwner, ResolvedButtonAppearance},
                event::{KeyCode, KeyState, Modifiers, PhysicalKeyCode, RawInputEvent, WindowId},
                layout::Constraints,
                math::Size,
                scene::SceneSwapchain,
                widget_tree::{NodeId, WidgetTree},
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
            widgets::screen_host::ScreenHost,
        };
        use std::{
            sync::mpsc,
            time::{Duration, Instant},
        };

        #[derive(Debug)]
        struct Observation {
            name_handle: WidgetHandle<TextField>,
            buttons:     [WidgetHandle<Button>; 2],
            appearance:  [ResolvedButtonAppearance; 2],
            name:        String,
            settled:     String,
            topology:    Vec<(NodeId, Option<NodeId>)>,
        }

        struct ObservedModal {
            modal:    NewTask,
            buttons:  Option<[WidgetHandle<Button>; 2]>,
            outgoing: mpsc::Sender<Observation>,
        }

        impl Screen for ObservedModal {
            fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
                self.modal.mount(cx);

                // NOTE: Test-only discovery captures the actual ordinary controls; it supplies no appearance or lifecycle behavior.
                let buttons: Vec<_> = cx
                    .tree
                    .iter_nodes()
                    .filter_map(|(node, _)| cx.tree.widget_handle::<Button>(node).ok())
                    .collect();
                self.buttons = Some(["Cancel", "Create"].map(|caption| {
                    buttons
                        .iter()
                        .find(|handle| cx.tree.read_widget(handle, |button| button.text.as_deref() == Some(caption)).unwrap())
                        .unwrap()
                        .clone()
                }));
            }

            fn mark_rebuild(&mut self) {
                self.modal.mark_rebuild();
            }

            fn take_rebuild_flag(&mut self) -> bool {
                self.modal.take_rebuild_flag()
            }

            fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
                if matches!(event, FusedInputEvent::KeyDown { key_code: KeyCode::F9, .. }) {
                    // This owner witness changes the real AppContext; native/OS theme delivery is not simulated or claimed.
                    cx.app.set_theme(super::super::super::todo_theme(true));
                    return true;
                }
                self.modal.handle_input(event, cx)
            }

            fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
                self.modal.flush_pending_actions(cx);
            }

            fn update(&mut self, tree: &mut WidgetTree) {
                self.modal.update(tree);
                let (Some(form), Some(buttons)) = (&self.modal.form, &self.buttons) else {
                    return;
                };
                let appearance = buttons
                    .each_ref()
                    .map(|handle| tree.read_widget(handle, |button| button.resolved_appearance().ok().cloned()).unwrap());
                let [Some(cancel), Some(create)] = appearance else { return };

                self.outgoing
                    .send(Observation {
                        name_handle: form.fields.name.clone(),
                        buttons:     buttons.clone(),
                        appearance:  [cancel, create],
                        name:        tree.read_widget(&form.fields.name, |field| field.text().to_owned()).unwrap(),
                        settled:     self.modal.name.clone(),
                        topology:    tree.iter_nodes().map(|(node, widget)| (node, widget.parent())).collect(),
                    })
                    .unwrap();
            }
        }

        struct Root(Option<mpsc::Sender<Observation>>);
        impl Screen for Root {
            fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
                cx.mount(widget(Label::new("Underlying screen"))).unwrap();
            }

            fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
                let model = Rc::new(RefCell::new(Planner::new(chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap())));
                cx.nav_open_modal(Box::new(ObservedModal {
                    modal:    NewTask::new(model, |_| {}),
                    buttons:  None,
                    outgoing: self.0.take().unwrap(),
                }));
            }

            fn take_rebuild_flag(&mut self) -> bool {
                false
            }
        }

        struct Worker {
            input:  Option<mpsc::Sender<RawInputEvent>>,
            thread: Option<std::thread::JoinHandle<()>>,
        }
        impl Drop for Worker {
            fn drop(&mut self) {
                drop(self.input.take());
                if let Some(thread) = self.thread.take() {
                    if let Err(error) = thread.join() {
                        eprintln!("modal owner worker failed: {error:?}");
                    }
                }
            }
        }

        let scenes = SceneSwapchain::new();
        let (input, events) = mpsc::channel();
        let (outgoing, observed) = mpsc::channel();
        let mut config = UiThreadConfig::new(
            super::super::super::todo_theme(false),
            Box::new(FontManagerTextEngine::new_with_system_ui()),
            Constraints::tight(Size::new(390.0, 660.0)),
        );
        config.initial_screen = Some(Box::new(move || Box::new(Root(Some(outgoing)))));
        let thread = spawn_ui_thread(
            config,
            || {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
                (tree, root)
            },
            events,
            scenes,
        );
        let mut worker = Worker {
            input:  Some(input),
            thread: Some(thread),
        };
        let wait = |predicate: &dyn Fn(&Observation) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let state = observed
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .expect("ordinary modal owner publication");
                if predicate(&state) {
                    return state;
                }
            }
        };
        let first = wait(&|_| true);
        let send = |event| worker.input.as_ref().unwrap().send(event).unwrap();

        send(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            text:      "Retained draft".into(),
            modifiers: Modifiers::default(),
        });
        let draft = wait(&|s| s.name == "Retained draft" && s.settled == "Retained draft");
        assert_eq!(draft.name_handle, first.name_handle);
        assert_eq!(draft.buttons, first.buttons);

        for state in [KeyState::Down, KeyState::Up] {
            send(RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: KeyCode::F9,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        let expected = super::super::super::todo_theme(true).colors.typography.primary;
        let dark = wait(&|s| s.appearance.iter().all(|appearance| appearance.content_color() == expected));
        assert_eq!(dark.name_handle, first.name_handle);
        assert_eq!(dark.buttons, first.buttons);
        assert_eq!(dark.topology, first.topology);
        assert_eq!((dark.name.as_str(), dark.settled.as_str()), ("Retained draft", "Retained draft"));
        for appearance in &dark.appearance {
            assert_eq!(appearance.request().configuration.owner, AppearanceConfigurationOwner::Framework);
            assert_eq!(appearance.request().configuration.generation, 0, "the form owns no prepared appearance generation");
        }
        assert_ne!(dark.appearance[0].content_color(), first.appearance[0].content_color());

        send(RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            text:      " kept focus".into(),
            modifiers: Modifiers::default(),
        });
        let retained = wait(&|s| s.name == "Retained draft kept focus" && s.settled == "Retained draft kept focus");
        assert_eq!(retained.name_handle, first.name_handle);
        assert_eq!(retained.buttons, first.buttons);
        assert_eq!(retained.topology, first.topology);
        drop(worker.input.take());
        worker.thread.take().unwrap().join().unwrap();
    }
}
