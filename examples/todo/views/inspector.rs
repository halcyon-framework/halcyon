use super::super::model::{Edit, Planner, Priority, ProjectId, TagId, Task, TaskId};
use chrono::{Datelike, NaiveDate};
use halcyon::{
    core::{
        app::ScreenContext,
        composite_text_edit::CompositeEditOutcome,
        composition::{flex, form_field, group_box, mount, scroll_area, widget},
        layout::{Alignment, EdgeInsets, FlexParams},
        paint::Color,
        popup::{PopupInteractionPolicy, PopupWidthPolicy},
        widget::Widget,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    engines::cell_source::ComboBoxCellEditorSpec,
    model::{
        date_value::DateValue,
        form_binder::{FormBinder, ValueSlot, ValueWriter},
        selection_resolver::{CommittedValue, OptionId},
    },
    prelude::{Button, Flex, Label, TextField},
    widgets::{
        checkbox::Checkbox,
        color_picker_field::ColorPickerField,
        combo_box::ComboBox,
        date_time_picker::{DateTimePicker, DateTimeSelection},
        divider::Divider,
        section_header::{SectionHeader, SectionHeaderEmphasis},
        spin_box::SpinBox,
        tag_input::{TagEntry, TagInput, TagItem},
        text_area::TextArea,
    },
};
use std::{cell::RefCell, rc::Rc};

fn srgb_byte(channel: f32) -> u8 {
    let channel = channel.clamp(0.0, 1.0);
    let encoded = if channel <= 0.003_130_8 { channel * 12.92 } else { 1.055 * channel.powf(1.0 / 2.4) - 0.055 };
    (encoded * 255.0).round() as u8
}

fn task_color(task: &Task) -> Color {
    let [r, g, b] = task.color.map(|value| f32::from(value) / 255.0);
    Color::from_srgb(r, g, b, 1.0)
}

fn date_selection(date: NaiveDate) -> DateTimeSelection {
    DateTimeSelection::Date(DateValue::new(date.year(), date.month() as u8, date.day() as u8).expect("civil date"))
}

fn choice(labels: Vec<String>, index: usize) -> ComboBox {
    let caption = labels[index].clone();
    let mut choice = ComboBox::simple(labels).with_interaction_policy(PopupInteractionPolicy {
        width: PopupWidthPolicy::MatchTrigger,
    });
    choice.set_text_input_enabled(false);
    choice
        .set_display_selection(Some(OptionId::from_raw(index as u64)), caption)
        .expect("selected option belongs to the form");

    choice
}

const MIN_FIELD_COLUMN_WIDTH: f32 = 128.0;
const GROUP_PADDING: f32 = 6.0;

fn tags(writer: ValueWriter<Vec<TagId>>, task: &Task) -> TagInput {
    TagInput::new()
        .with_enabled(!task.completed)
        .with_items(
            TagId::ALL
                .into_iter()
                .map(|id| TagItem {
                    id:      id as u64,
                    label:   id.name().into(),
                    group:   None,
                    enabled: true,
                })
                .collect(),
        )
        .with_selection(&task.tags.iter().map(|id| *id as u64).collect::<Vec<_>>())
        .with_placeholder("Add tags")
        .on_change(move |entries| {
            let ids = entries
                .iter()
                .filter_map(|entry| match entry {
                    TagEntry::Item(id) => TagId::ALL.iter().find(|tag| **tag as u64 == *id).copied(),
                    TagEntry::Custom(_) => None,
                })
                .collect();

            writer.set(ids);
        })
}

fn notes(writer: ValueWriter<String>, task: &Task) -> TextArea {
    let mut notes = TextArea::new()
        .with_placeholder("Task notes")
        .with_fixed_height(88.0)
        .with_text(&task.notes)
        .with_enabled(!task.completed);
    notes.set_on_change(move |text| writer.set(text.to_owned()));

    notes
}

// One continuous attachment to one subject. Callbacks own only their slot's
// writer; retiring the descendants retires all receivers for this session.
struct FormValues {
    binder:    FormBinder,
    subject:   TaskId,
    name:      ValueSlot<String>,
    project:   ValueSlot<ProjectId>,
    priority:  ValueSlot<Priority>,
    completed: ValueSlot<bool>,
    color:     ValueSlot<[u8; 3]>,
    date:      ValueSlot<NaiveDate>,
    estimate:  ValueSlot<u16>,
    tags:      ValueSlot<Vec<TagId>>,
    notes:     ValueSlot<String>,
}

impl FormValues {
    fn new(subject: TaskId) -> Self {
        let binder = FormBinder::new();

        Self {
            subject,
            name: binder.slot(),
            project: binder.slot(),
            priority: binder.slot(),
            completed: binder.slot(),
            color: binder.slot(),
            date: binder.slot(),
            estimate: binder.slot(),
            tags: binder.slot(),
            notes: binder.slot(),
            binder,
        }
    }

    fn drain(&mut self, cx: &ScreenContext<'_>) -> FormEdits {
        let mut edits = Vec::new();

        // NOTE: All slots are allocated by this binder and retained with the same task session.
        self.binder.bind(cx, |values| {
            // Permission-changing completion is deliberately last.
            if let Some(value) = values.take(&self.name).expect("session name slot") {
                edits.push(Edit::Title(value));
            }

            if let Some(value) = values.take(&self.project).expect("session project slot") {
                edits.push(Edit::Project(value));
            }

            if let Some(value) = values.take(&self.priority).expect("session priority slot") {
                edits.push(Edit::Priority(value));
            }

            if let Some(value) = values.take(&self.color).expect("session color slot") {
                edits.push(Edit::Color(value));
            }

            if let Some(value) = values.take(&self.date).expect("session date slot") {
                edits.push(Edit::Due(value));
            }

            if let Some(value) = values.take(&self.estimate).expect("session estimate slot") {
                edits.push(Edit::Estimate(value));
            }

            if let Some(value) = values.take(&self.tags).expect("session tags slot") {
                edits.push(Edit::Tags(value));
            }

            if let Some(value) = values.take(&self.notes).expect("session notes slot") {
                edits.push(Edit::Notes(value));
            }

            if let Some(value) = values.take(&self.completed).expect("session completion slot") {
                edits.push(Edit::Completed(value));
            }
        });

        FormEdits { subject: self.subject, edits }
    }
}

pub(crate) struct FormEdits {
    subject: TaskId,
    edits:   Vec<Edit>,
}

impl FormEdits {
    pub(crate) fn apply(self, planner: &mut Planner) {
        for edit in self.edits {
            planner.edit(self.subject, edit);
        }
    }
}

struct Fields {
    root:      WidgetHandle<Flex>,
    values:    FormValues,
    name:      WidgetHandle<TextField>,
    project:   WidgetHandle<ComboBox>,
    priority:  WidgetHandle<ComboBox>,
    completed: WidgetHandle<Checkbox>,
    color:     WidgetHandle<ColorPickerField>,
    date:      WidgetHandle<DateTimePicker>,
    estimate:  WidgetHandle<SpinBox>,
    tags:      WidgetHandle<TagInput>,
    notes:     WidgetHandle<TextArea>,
    projected: Task,
}

impl Fields {
    fn mount(tree: &mut WidgetTree, parent: NodeId, task: Task) -> Self {
        let ((root, ()),) = mount(
            tree,
            parent,
            scroll_area(flex(
                Flex::row(),
                (group_box("Inspector", flex(Flex::column().with_spacing(8.0), ()).capture())
                    .with_padding(GROUP_PADDING)
                    .with_label_size(13.0)
                    .with_flex(FlexParams::new(1.0, 0.0, MIN_FIELD_COLUMN_WIDTH + 2.0 * GROUP_PADDING)),),
            ))
            .with_horizontal_scrollbar(true)
            .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("TODO inspector fields");
        let root = tree.resolve_widget(&root).expect("new inspector fields root");

        Self::mount_controls(tree, root, task)
    }

    fn mount_controls(tree: &mut WidgetTree, root: NodeId, task: Task) -> Self {
        let values = FormValues::new(task.id);

        let completed_writer = values.completed.writer();
        let mut completed = Checkbox::new().with_label("Completed");
        completed.set_checked(task.completed);
        let completed = completed.on_toggle_changed(move |value| completed_writer.set(value));

        let name_writer = values.name.writer();
        let mut name = TextField::new().with_text(&task.title).with_enabled(!task.completed);
        name.set_on_change(move |text| name_writer.set(text.to_owned()));

        let project_writer = values.project.writer();
        let mut project = choice(ProjectId::ALL.map(|project| project.name().into()).to_vec(), task.project as usize);
        project.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(project) = ProjectId::ALL.get(id.raw() as usize)
            {
                project_writer.set(*project);
            }
        });

        let priority_writer = values.priority.writer();
        let mut priority = choice(Priority::ALL.map(|priority| priority.name().into()).to_vec(), task.priority as usize);
        priority.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(priority) = Priority::ALL.get(id.raw() as usize)
            {
                priority_writer.set(*priority);
            }
        });

        let date_writer = values.date.writer();
        let date = DateTimePicker::new(date_selection(task.due))
            .expect("date mode")
            .with_enabled(!task.completed)
            .on_commit(move |selection| {
                if let DateTimeSelection::Date(date) = selection {
                    let value = NaiveDate::from_ymd_opt(date.year, date.month.into(), date.day.into()).expect("checked picker date");
                    date_writer.set(value);
                }
            });

        let estimate_writer = values.estimate.writer();
        let mut estimate = SpinBox::new()
            .with_min(0)
            .with_max(1440)
            .with_step(15)
            .with_value(i64::from(task.estimate))
            .on_value_changed(move |value| estimate_writer.set(u16::try_from(value).expect("bounded minute estimate")));
        estimate.set_disabled(task.completed);

        let color_writer = values.color.writer();
        let mut color = ColorPickerField::new().with_color(task_color(&task)).with_enabled(!task.completed);
        color.set_on_committed(move |color| color_writer.set([color.r, color.g, color.b].map(srgb_byte)));

        let completed = mount(tree, root, widget(completed).capture()).expect("TODO completion field");

        mount(tree, root, widget(Label::new("Name"))).expect("TODO name caption");
        let name = mount(tree, root, widget(name).capture()).expect("TODO name field");

        let (project, priority) = mount(
            tree,
            root,
            flex(
                Flex::row().with_spacing(8.0).with_align_items(Alignment::Center).with_wrap(),
                (
                    form_field("Project", widget(project).capture())
                        .with_spacing(3.0)
                        .with_flex(FlexParams::new(1.0, 1.0, MIN_FIELD_COLUMN_WIDTH)),
                    form_field("Priority", widget(priority).capture())
                        .with_spacing(3.0)
                        .with_flex(FlexParams::new(1.0, 1.0, MIN_FIELD_COLUMN_WIDTH)),
                ),
            ),
        )
        .expect("TODO classification fields");

        if task.completed {
            for handle in [&project, &priority] {
                tree.request_widget_enabled_handle(handle, false)
                    .expect("mounted inspector Choice availability");
            }
        }

        // Reserve each schedule control's natural width, then wrap whole fields.
        let (date, estimate, color) = mount(
            tree,
            root,
            flex(
                Flex::row().with_spacing(8.0).with_align_items(Alignment::Center).with_wrap(),
                (
                    form_field("Due date", widget(date).capture())
                        .with_spacing(3.0)
                        .with_flex(FlexParams::new(1.0, 0.0, 0.0)),
                    form_field("Estimate (min)", widget(estimate).capture())
                        .with_spacing(3.0)
                        .with_flex(FlexParams::new(1.0, 0.0, 0.0)),
                    form_field("Color", widget(color).capture()).with_spacing(3.0),
                ),
            ),
        )
        .expect("TODO schedule fields");

        mount(tree, root, widget(Label::new("Tags"))).expect("TODO tags caption");
        let tags = mount(tree, root, widget(tags(values.tags.writer(), &task)).capture()).expect("TODO tags field");

        mount(tree, root, widget(Divider::horizontal())).expect("TODO notes divider");
        mount(tree, root, widget(SectionHeader::new("Notes").with_emphasis(SectionHeaderEmphasis::Subtle))).expect("TODO notes caption");
        let notes = mount(tree, root, widget(notes(values.notes.writer(), &task)).capture()).expect("TODO notes field");

        let root = tree.widget_handle(root).expect("inspector's retained GroupBox root");

        Self {
            root,
            values,
            name,
            project,
            priority,
            completed,
            color,
            date,
            estimate,
            tags,
            notes,
            projected: task,
        }
    }

    fn project(&mut self, tree: &mut WidgetTree, task: Task) {
        let old = &self.projected;
        assert_eq!(old.id, task.id, "field session cannot retarget");

        // NOTE: Retargeting creates a new Fields session; projection updates the handles captured for this task.
        if old.title != task.title {
            tree.set_text_field_text(&self.name, &task.title).expect("current inspector name");
        }

        if old.completed != task.completed {
            tree.update_widget(&self.completed, |completed, effects| {
                completed.set_checked(task.completed);
                effects.invalidate_paint();
            })
            .expect("current inspector completion");
        }

        if old.color != task.color {
            tree.update_widget(&self.color, |color, effects| {
                color.set_color(task_color(&task));
                effects.invalidate_paint();
            })
            .expect("current inspector color");
        }

        if old.due != task.due {
            tree.update_widget(&self.date, |date, effects| {
                date.set_value(date_selection(task.due)).expect("date mode");
                effects.invalidate_paint();
            })
            .expect("current inspector due date");
        }

        if old.estimate != task.estimate {
            tree.update_widget(&self.estimate, |estimate, effects| {
                if estimate.value() != i64::from(task.estimate) {
                    estimate.set_value(i64::from(task.estimate));
                    effects.invalidate_paint();
                }
            })
            .expect("current inspector estimate");
        }

        if old.tags != task.tags {
            let ids = task.tags.iter().map(|id| *id as u64).collect::<Vec<_>>();
            tree.update_widget(&self.tags, |tags, invalidation| tags.set_selection(&ids, invalidation))
                .expect("current inspector tags");
        }

        if old.notes != task.notes {
            tree.update_widget(&self.notes, |notes, invalidation| notes.replace_text(&task.notes, invalidation))
                .expect("current inspector notes");
        }

        if old.completed != task.completed {
            let enabled = !task.completed;
            request_field_enabled(tree, &self.name, enabled);
            request_field_enabled(tree, &self.project, enabled);
            request_field_enabled(tree, &self.priority, enabled);
            request_field_enabled(tree, &self.color, enabled);
            request_field_enabled(tree, &self.date, enabled);
            request_field_enabled(tree, &self.estimate, enabled);
            request_field_enabled(tree, &self.tags, enabled);
            request_field_enabled(tree, &self.notes, enabled);
        }

        self.projected = task;
    }
}

fn request_field_enabled<W: Widget>(tree: &mut WidgetTree, handle: &WidgetHandle<W>, enabled: bool) {
    tree.request_widget_enabled_handle(handle, enabled)
        .expect("mounted inspector field availability");
}

pub(crate) struct TaskForm {
    pub(crate) root:  WidgetHandle<Flex>,
    actions:          Option<WidgetHandle<Flex>>,
    fields:           Fields,
    revision:         u64,
    pending_revision: u64,
}

impl TaskForm {
    pub(crate) fn sync_choices(&mut self, cx: &mut ScreenContext<'_>) -> Result<(), CompositeEditOutcome> {
        let tree = cx.tree.as_deref_mut().ok_or(CompositeEditOutcome::Unavailable)?;
        let task = &self.fields.projected;
        let choices = [
            (self.fields.project.clone(), task.project.name(), ProjectId::ALL.map(|value| value.name()).to_vec()),
            (self.fields.priority.clone(), task.priority.name(), Priority::ALL.map(|value| value.name()).to_vec()),
        ];

        let mut requests = Vec::new();

        // NOTE: Post-route projection selects the current field session before Choice synchronization.
        for (handle, caption, labels) in choices {
            if tree
                .read_widget(&handle, |choice| choice.input_text() == caption)
                .expect("current inspector Choice")
            {
                continue;
            }

            requests.push((
                handle,
                ComboBoxCellEditorSpec {
                    current_value: caption.into(),
                    options:       labels.into_iter().map(|label| (label.into(), label.into())).collect(),
                },
            ));
        }

        if requests.is_empty() {
            self.revision = self.pending_revision;
            return Ok(());
        }

        cx.with_composite_editors(|owner| {
            for (handle, spec) in requests {
                let reply = owner.sync_combo_box_handle(&handle, spec).expect("current inspector Choice at settlement");

                if !reply.applied() {
                    return Err(reply.outcome);
                }
            }

            Ok(())
        })??;

        self.revision = self.pending_revision;

        Ok(())
    }

    pub(crate) fn mount(tree: &mut WidgetTree, parent: NodeId, model: &Rc<RefCell<Planner>>, id: TaskId) -> Self {
        let planner = model.borrow();
        let task = planner.draft(id).expect("selected task").clone();
        let revision = planner.editor_revision();
        drop(planner);

        let (root, ()) = mount(tree, parent, flex(Flex::column().with_padding(EdgeInsets::all(2.0)), ()).capture()).expect("TODO inspector outer form");
        let parent = tree.resolve_widget(&root).expect("new inspector outer form");
        let fields = Fields::mount(tree, parent, task);

        Self {
            root,
            actions: None,
            fields,
            revision,
            pending_revision: revision,
        }
    }

    pub(crate) fn project_actions(
        &mut self,
        tree: &mut WidgetTree,
        has_draft: bool,
        buttons: impl FnOnce() -> [Button; 2],
    ) -> Option<[WidgetHandle<Button>; 2]> {
        if !has_draft {
            if let Some(actions) = self.actions.take() {
                let actions = tree.resolve_widget(&actions).expect("current inspector action row");
                tree.remove_node(actions);
            }
            return None;
        }

        if self.actions.is_some() {
            return None;
        }

        let root = tree.resolve_widget(&self.fields.root).expect("current inspector fields root");
        let [apply, cancel] = buttons();

        let (actions, (apply, cancel, ())) = mount(
            tree,
            root,
            flex(
                Flex::row().with_spacing(6.0).with_align_items(Alignment::Center).with_wrap(),
                (widget(apply).capture(), widget(cancel).capture(), widget(Label::new("Unapplied edits"))),
            )
            .capture(),
        )
        .expect("TODO inspector actions");
        self.actions = Some(actions);

        Some([apply, cancel])
    }

    pub(crate) fn drain(&mut self, cx: &ScreenContext<'_>) -> FormEdits {
        self.fields.values.drain(cx)
    }

    pub(crate) fn project(&mut self, tree: &mut WidgetTree, model: &Rc<RefCell<Planner>>, id: TaskId) -> bool {
        let planner = model.borrow();
        let revision = planner.editor_revision();
        if self.revision == revision && self.fields.projected.id == id {
            return false;
        }

        let task = planner.draft(id).expect("selected task").clone();
        drop(planner);

        let retargeted = self.fields.projected.id != task.id;
        if retargeted {
            // Preserve the outer form, sealed scroll content and GroupBox root.
            // Only ordinary descendants and their old subject capabilities retire.
            self.actions = None;
            let root = tree.resolve_widget(&self.fields.root).expect("current inspector fields root");
            for child in tree.children(root).to_vec() {
                tree.remove_node(child);
            }
            self.fields = Fields::mount_controls(tree, root, task);
        } else {
            self.fields.project(tree, task);
        }

        self.pending_revision = revision;

        retargeted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::scroll_link::ScrollAxis,
        widgets::{groupbox::GroupBox, scroll_area::ScrollArea},
    };

    fn assert_inspector_shell(tree: &WidgetTree, body: &WidgetHandle<Flex>) -> [NodeId; 4] {
        let body = tree.resolve_widget(body).unwrap();
        let group = tree.parent(body).unwrap();
        let row = tree.parent(group).unwrap();
        let scroll = tree.parent(row).unwrap();
        assert_eq!(tree.children(scroll), [row]);
        assert_eq!(tree.children(row), [group]);
        assert_eq!(tree.children(group), [body]);
        assert!(tree.node(row).unwrap().widget().as_any().is::<Flex>());
        let scroll_node = tree.node(scroll).unwrap();
        let area = scroll_node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        assert_eq!(area.content(), row);
        assert_eq!(area.supported_scroll_axis(), ScrollAxis::Both);
        assert_eq!(scroll_node.flex, FlexParams::flexible(1.0));
        let group_node = tree.node(group).unwrap();
        let group_box = group_node.widget().as_any().downcast_ref::<GroupBox>().unwrap();
        assert_eq!(group_box.content, Some(body));
        assert_eq!(group_box.label, "Inspector");
        assert_eq!(group_box.label_size, 13.0);
        assert_eq!([group_box.padding.left, group_box.padding.top, group_box.padding.right, group_box.padding.bottom], [GROUP_PADDING; 4]);
        assert_eq!(group_node.flex, FlexParams::new(1.0, 0.0, MIN_FIELD_COLUMN_WIDTH + 2.0 * GROUP_PADDING));
        [scroll, row, group, body]
    }

    #[test]
    fn typed_form_values_are_subject_local_lossless_and_retire_only_inner_fields() {
        use halcyon::core::app::{AppContext, ModalStack, ScreenStack};

        let mut app = AppContext::new(super::super::super::todo_theme(false));
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap())));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let (a, b) = (TaskId(1), TaskId(10));
        let mut form = TaskForm::mount(&mut tree, root, &model, a);
        let mut independent = TaskForm::mount(&mut tree, root, &model, a);
        let outer = form.root.clone();
        let inner = form.fields.root.clone();
        let group = tree.parent(tree.resolve_widget(&inner).unwrap()).unwrap();
        let content = tree.parent(group).unwrap();
        let scroll = tree.parent(content).unwrap();
        let shell = assert_inspector_shell(&tree, &inner);
        let shell_handles = shell.map(|node| tree.any_widget_handle(node).unwrap());
        let name_handle = form.fields.name.clone();
        let old_name = form.fields.values.name.writer();
        let old_notes = form.fields.values.notes.writer();
        let values = &form.fields.values;

        values.name.writer().set("Owned A".into());
        values.notes.writer().set("first\nsecond λ".into());
        values.project.writer().set(ProjectId::ALL[1]);
        values.priority.writer().set(Priority::ALL[1]);
        let due = NaiveDate::from_ymd_opt(2040, 2, 29).unwrap();
        values.date.writer().set(due);
        values.estimate.writer().set(1439);
        values.color.writer().set([1, 128, 254]);
        values.tags.writer().set(vec![TagId::ALL[0], TagId::ALL[1]]);
        values.completed.writer().set(true);
        independent.fields.values.name.writer().set("Independent".into());

        form.drain(&cx).apply(&mut model.borrow_mut());

        let draft = model.borrow().draft(a).unwrap().clone();
        assert_eq!(draft.title, "Owned A");
        assert_eq!(draft.notes, "first\nsecond λ");
        assert_eq!(draft.project, ProjectId::ALL[1]);
        assert_eq!(draft.priority, Priority::ALL[1]);
        assert_eq!(draft.due, due);
        assert_eq!(draft.estimate, 1439);
        assert_eq!(draft.color, [1, 128, 254]);
        assert_eq!(draft.tags, vec![TagId::ALL[0], TagId::ALL[1]]);
        assert!(draft.completed, "non-completion fields settle before the lock");
        assert_eq!(independent.drain(&cx).edits.len(), 1, "another receiver is not consumed");

        form.project(&mut tree, &model, b);

        assert_eq!(form.root, outer);
        assert_eq!(form.fields.root, inner);
        assert_eq!(tree.parent(tree.resolve_widget(&inner).unwrap()), Some(group));
        assert_eq!(tree.parent(group), Some(content));
        assert_eq!(tree.parent(content), Some(scroll));
        assert_eq!(assert_inspector_shell(&tree, &inner), shell);
        assert_eq!(shell_handles.each_ref().map(|handle| tree.resolve_widget(handle).unwrap()), shell);
        assert!(tree.resolve_widget(&name_handle).is_err());

        let b_before = model.borrow().draft(b).unwrap().clone();
        old_name.set("late A".into());
        old_notes.set("late notes".into());
        form.drain(&cx).apply(&mut model.borrow_mut());

        assert_eq!(model.borrow().draft(b), Some(&b_before));
        assert_eq!(model.borrow().draft(a), Some(&draft));

        form.project(&mut tree, &model, a);
        assert_eq!(assert_inspector_shell(&tree, &inner), shell);
        assert_eq!(shell_handles.each_ref().map(|handle| tree.resolve_widget(handle).unwrap()), shell);
        assert_eq!(tree.read_widget(&form.fields.name, |name| name.text().to_owned()).unwrap(), "Owned A");
        assert_eq!(tree.read_widget(&form.fields.notes, |notes| notes.text().to_owned()).unwrap(), "first\nsecond λ");

        let fresh = form.fields.name.clone();
        let predecessor_name = form.fields.values.name.writer();
        tree.remove_node(tree.resolve_widget(&form.root).unwrap());
        let mut replacement = TaskForm::mount(&mut tree, root, &model, a);

        predecessor_name.set("later retired".into());
        let pending = replacement.drain(&cx);
        assert!(pending.edits.is_empty(), "the immediate predecessor cannot deliver to its remount, before model policy runs");
        pending.apply(&mut model.borrow_mut());
        assert!(tree.resolve_widget(&fresh).is_err());
        assert_eq!(model.borrow().draft(a), Some(&draft));
    }

    #[test]
    fn typed_inspector_projection_keeps_notes_and_tags_mounts() {
        use halcyon::core::app::{AppContext, ModalStack, ScreenStack};

        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap())));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let id = TaskId(1);
        let mut form = TaskForm::mount(&mut tree, root, &model, id);
        let outer = form.root.clone();
        let fields = form.fields.root.clone();
        let name = form.fields.name.clone();
        let old_notes = form.fields.notes.clone();
        let old_tags = form.fields.tags.clone();
        let notes_node = tree.resolve_widget(&old_notes).unwrap();
        let tags_node = tree.resolve_widget(&old_tags).unwrap();
        let notes_parent = tree.parent(notes_node);
        let tags_parent = tree.parent(tags_node);
        let children = tree.children(tags_node);
        assert_eq!(children.len(), 1, "the ordinary mounted TagInput has its real inline child");
        let child = children[0];
        let inline = tree.widget_handle::<halcyon::widgets::text_field::TextField>(child).unwrap();
        let child_identity = tree.widget_id_for_node(child).unwrap();
        let original = model.borrow().draft(id).unwrap().clone();
        let replacement_tags = vec![TagId::Finance, TagId::Design];

        {
            let mut planner = model.borrow_mut();
            assert!(planner.edit(id, Edit::Title("Projected title λ".into())));
            assert!(planner.edit(id, Edit::Notes("Projected notes\nremain editable λ 日本語".into())));
            assert!(planner.edit(id, Edit::Tags(replacement_tags.clone())));
        }

        form.project(&mut tree, &model, id);

        assert_eq!(tree.resolve_widget(&old_notes), Ok(notes_node), "same-task Notes projection retains its concrete mount");
        assert_eq!(tree.resolve_widget(&old_tags), Ok(tags_node), "same-task Tags projection retains its concrete mount");
        assert_eq!(form.fields.notes, old_notes);
        assert_eq!(form.fields.tags, old_tags);
        assert_eq!(tree.resolve_widget(&form.fields.notes), Ok(notes_node));
        assert_eq!(tree.resolve_widget(&form.fields.tags), Ok(tags_node));
        assert_eq!(tree.read_widget(&form.fields.notes, |notes| notes.text().to_owned()).unwrap(), "Projected notes\nremain editable λ 日本語");
        assert_eq!(tree.read_widget(&form.fields.tags, TagInput::committed_ids).unwrap(), replacement_tags.iter().map(|id| *id as u64).collect::<Vec<_>>());
        assert_eq!(form.root, outer);
        assert_eq!(form.fields.root, fields);
        assert_eq!(form.fields.name, name);
        assert_eq!(tree.read_widget(&name, |name| name.text().to_owned()).unwrap(), "Projected title λ");
        assert_eq!(tree.parent(notes_node), notes_parent);
        assert_eq!(tree.parent(tags_node), tags_parent);
        assert_eq!(tree.children(tags_node), children);
        assert_eq!(tree.resolve_widget(&inline), Ok(child));
        assert_eq!(tree.widget_id_for_node(child), Some(child_identity));
        let mut app = AppContext::new(super::super::super::todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let revision = model.borrow().editor_revision();
        assert!(form.drain(&cx).edits.is_empty(), "projection cannot feed model edits back through installed sinks");
        assert_eq!(model.borrow().editor_revision(), revision);

        let current = (form.fields.notes.clone(), form.fields.tags.clone());
        form.project(&mut tree, &model, id);
        assert_eq!((form.fields.notes.clone(), form.fields.tags.clone()), current);
        assert_eq!(tree.resolve_widget(&inline), Ok(child));
        assert!(form.drain(&cx).edits.is_empty());

        model.borrow_mut().cancel(id);
        form.project(&mut tree, &model, id);
        assert_eq!((form.fields.notes.clone(), form.fields.tags.clone()), current);
        assert_eq!(tree.read_widget(&old_notes, |notes| notes.text().to_owned()).unwrap(), original.notes);
        assert_eq!(tree.read_widget(&name, |name| name.text().to_owned()).unwrap(), original.title);
        assert_eq!(tree.read_widget(&old_tags, TagInput::committed_ids).unwrap(), original.tags.iter().map(|id| *id as u64).collect::<Vec<_>>());
        assert_eq!(tree.resolve_widget(&inline), Ok(child));
        assert_eq!(tree.widget_id_for_node(child), Some(child_identity));
        assert_eq!(form.root, outer);
        assert_eq!(form.fields.name, name);
        assert!(form.drain(&cx).edits.is_empty());
    }

    #[test]
    fn typed_form_apply_cancel_and_failed_apply_keep_the_same_session_without_replay() {
        use halcyon::core::app::{AppContext, ModalStack, ScreenStack};

        let mut app = AppContext::new(super::super::super::todo_theme(false));
        let (mut screens, mut modals) = (ScreenStack::new(), ModalStack::new());
        let cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let mut planner = Planner::new(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap());
        let id = TaskId(1);
        let mut values = FormValues::new(id);
        let name = values.name.writer();

        name.set(String::new());
        values.drain(&cx).apply(&mut planner);
        assert!(planner.apply(id).is_err());
        assert!(planner.has_draft(id));

        name.set("Valid title".into());
        values.drain(&cx).apply(&mut planner);
        assert!(planner.apply(id).unwrap());
        values.drain(&cx).apply(&mut planner);
        assert!(!planner.has_draft(id));

        name.set("Discard".into());
        values.drain(&cx).apply(&mut planner);
        planner.cancel(id);
        values.drain(&cx).apply(&mut planner);
        assert!(!planner.has_draft(id));

        name.set("Next accepted edit".into());
        values.drain(&cx).apply(&mut planner);
        assert_eq!(planner.draft(id).unwrap().title, "Next accepted edit");
        assert_eq!(values.subject, id);
    }

    #[test]
    fn todo_chrome_schedule_wraps_without_replacing_fields_or_values() {
        use halcyon::{
            core::{
                app::{EngineTicker, layout_tree},
                layout::Constraints,
                math::Size,
                rect_authority::LayoutAuthorityGuard,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };

        for dark in [false, true] {
            let theme = super::super::super::todo_theme(dark);
            let stock = if dark { halcyon::core::theme::Theme::dark() } else { halcyon::core::theme::Theme::light() };
            assert_eq!(theme.colors.accents.primary, stock.colors.accents.primary);
            assert_eq!(theme.colors.accents.hover, stock.colors.accents.hover);

            let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 12, 2).unwrap())));
            let id = TaskId(10);
            let original = model.borrow().task(id).unwrap().clone();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let form = TaskForm::mount(&mut tree, root, &model, id);
            let shell = assert_inspector_shell(&tree, &form.fields.root);
            let shell_handles = shell.map(|node| tree.any_widget_handle(node).unwrap());
            tree.set_flex(tree.resolve_widget(&form.root).unwrap(), FlexParams::flexible(1.0));
            let fields = [
                tree.resolve_widget(&form.fields.completed).unwrap(),
                tree.resolve_widget(&form.fields.name).unwrap(),
                tree.resolve_widget(&form.fields.date).unwrap(),
                tree.resolve_widget(&form.fields.estimate).unwrap(),
                tree.resolve_widget(&form.fields.color).unwrap(),
            ];
            let identities = fields.map(|node| tree.widget_id_for_node(node).unwrap());
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let start = std::time::Instant::now();
            let mut ticker = EngineTicker::new(start);

            for (frame, width) in [320.0, 220.0, 140.0, 320.0].into_iter().enumerate() {
                ticker.begin_frame_at(start + std::time::Duration::from_millis(frame as u64 * 16));

                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(width, 620.0)), &theme, &mut text, None);
                }

                let [completed, name, due, estimate, color] = fields.map(|node| tree.get_absolute_paint_rect(node).unwrap());
                assert!(completed.bottom() <= name.y);
                assert_eq!(color.height, name.height);
                assert_eq!(color.height, theme.geometry.text_field.height);
                if width == 320.0 {
                    assert_eq!(due.y, estimate.y);
                    assert!(due.right() <= estimate.x);
                    assert_eq!(due.y, color.y);
                    assert!(estimate.right() <= color.x);
                } else {
                    assert!(estimate.y >= due.bottom() || color.y >= due.bottom(), "complete fields wrap without squeezing their controls");
                }
                assert_eq!(fields.map(|node| tree.widget_id_for_node(node).unwrap()), identities);
                assert_eq!(assert_inspector_shell(&tree, &form.fields.root), shell);
                assert_eq!(shell_handles.each_ref().map(|handle| tree.resolve_widget(handle).unwrap()), shell);
                assert_eq!(model.borrow().task(id).unwrap(), &original);
            }
        }
    }

    #[test]
    fn color_commit_round_trips_rgb_bytes() {
        for bytes in [[196, 161, 106], [110, 145, 120], [100, 135, 170], [145, 125, 170], [0, 255, 128]] {
            let [r, g, b] = bytes.map(|value| f32::from(value) / 255.0);
            let linear = Color::from_srgb(r, g, b, 1.0);
            assert_eq!([linear.r, linear.g, linear.b].map(srgb_byte), bytes);
        }
    }
}
