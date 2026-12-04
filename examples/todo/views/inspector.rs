use super::super::model::{Edit, Planner, Priority, ProjectId, TagId, Task, TaskId};
use super::super::views::mounted_mut;
use chrono::{Datelike, NaiveDate};
use halcyon::core::app::ScreenContext;
use halcyon::core::composite_text_edit::CompositeEditOutcome;
use halcyon::core::layout::{Alignment, EdgeInsets, FlexParams};
use halcyon::core::paint::Color;
use halcyon::core::popup::{PopupInteractionPolicy, PopupWidthPolicy};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::engines::cell_source::ComboBoxCellEditorSpec;
use halcyon::model::date_value::DateValue;
use halcyon::model::form_binder::{FormBinder, ValueSlot, ValueWriter};
use halcyon::model::selection_resolver::{CommittedValue, OptionId};
use halcyon::prelude::{Button, Flex, Label, TextField};
use halcyon::widgets::checkbox::Checkbox;
use halcyon::widgets::color_picker_field::ColorPickerField;
use halcyon::widgets::combo_box::ComboBox;
use halcyon::widgets::date_time_picker::{DateTimePicker, DateTimeSelection};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::section_header::{SectionHeader, SectionHeaderEmphasis};
use halcyon::widgets::spin_box::SpinBox;
use halcyon::widgets::tag_input::{TagEntry, TagInput, TagItem};
use halcyon::widgets::text_area::TextArea;
use std::cell::RefCell;
use std::rc::Rc;

fn srgb_byte(channel: f32) -> u8 {
    let channel = channel.clamp(0.0, 1.0);
    let encoded = if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

fn task_color(task: &Task) -> Color {
    let [r, g, b] = task.color.map(|value| f32::from(value) / 255.0);
    Color::from_srgb(r, g, b, 1.0)
}

fn date_selection(date: NaiveDate) -> DateTimeSelection {
    DateTimeSelection::Date(
        DateValue::new(date.year(), date.month() as u8, date.day() as u8).expect("civil date"),
    )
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

fn field_row(tree: &mut WidgetTree, parent: NodeId) -> NodeId {
    tree.add_child(
        parent,
        Box::new(
            Flex::row()
                .with_spacing(8.0)
                .with_align_items(Alignment::Center)
                .with_wrap(),
        ),
        None,
        0,
    )
}

fn field_slot(tree: &mut WidgetTree, row: NodeId, layout: Flex) -> NodeId {
    let slot = tree.add_child(row, Box::new(layout), None, 0);
    tree.set_flex(slot, FlexParams::new(1.0, 1.0, MIN_FIELD_COLUMN_WIDTH));
    slot
}

fn field_column(tree: &mut WidgetTree, parent: NodeId, title: &str) -> NodeId {
    let column = field_slot(tree, parent, Flex::column().with_spacing(3.0));
    tree.add_child(column, Box::new(Label::new(title)), None, 0);
    column
}

fn tags(writer: ValueWriter<Vec<TagId>>, task: &Task) -> TagInput {
    TagInput::new()
        .with_enabled(!task.completed)
        .with_items(
            TagId::ALL
                .into_iter()
                .map(|id| TagItem {
                    id: id as u64,
                    label: id.name().into(),
                    group: None,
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
                    TagEntry::Item(id) => {
                        TagId::ALL.iter().find(|tag| **tag as u64 == *id).copied()
                    }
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
    binder: FormBinder,
    subject: TaskId,
    name: ValueSlot<String>,
    project: ValueSlot<ProjectId>,
    priority: ValueSlot<Priority>,
    completed: ValueSlot<bool>,
    color: ValueSlot<[u8; 3]>,
    date: ValueSlot<NaiveDate>,
    estimate: ValueSlot<u16>,
    tags: ValueSlot<Vec<TagId>>,
    notes: ValueSlot<String>,
}

impl FormValues {
    fn new(subject: TaskId) -> Self {
        let binder = FormBinder::new();
        Self { subject, name: binder.slot(), project: binder.slot(), priority: binder.slot(),
            completed: binder.slot(), color: binder.slot(), date: binder.slot(),
            estimate: binder.slot(), tags: binder.slot(), notes: binder.slot(), binder }
    }

    fn drain(&mut self, cx: &ScreenContext<'_>) -> FormEdits {
        let mut edits = Vec::new();
        self.binder.bind(cx, |values| {
            // Permission-changing completion is deliberately last.
            if let Some(value) = values.take(&self.name).expect("session name slot") { edits.push(Edit::Title(value)); }
            if let Some(value) = values.take(&self.project).expect("session project slot") { edits.push(Edit::Project(value)); }
            if let Some(value) = values.take(&self.priority).expect("session priority slot") { edits.push(Edit::Priority(value)); }
            if let Some(value) = values.take(&self.color).expect("session color slot") { edits.push(Edit::Color(value)); }
            if let Some(value) = values.take(&self.date).expect("session date slot") { edits.push(Edit::Due(value)); }
            if let Some(value) = values.take(&self.estimate).expect("session estimate slot") { edits.push(Edit::Estimate(value)); }
            if let Some(value) = values.take(&self.tags).expect("session tags slot") { edits.push(Edit::Tags(value)); }
            if let Some(value) = values.take(&self.notes).expect("session notes slot") { edits.push(Edit::Notes(value)); }
            if let Some(value) = values.take(&self.completed).expect("session completion slot") { edits.push(Edit::Completed(value)); }
        });
        FormEdits { subject: self.subject, edits }
    }
}

pub(crate) struct FormEdits {
    subject: TaskId,
    edits: Vec<Edit>,
}

impl FormEdits {
    pub(crate) fn apply(self, planner: &mut Planner) {
        for edit in self.edits {
            planner.edit(self.subject, edit);
        }
    }
}

struct Fields {
    root: NodeId,
    values: FormValues,
    name: NodeId,
    project: NodeId,
    priority: NodeId,
    completed: NodeId,
    color: NodeId,
    date: NodeId,
    estimate: NodeId,
    tags: NodeId,
    notes: NodeId,
    projected: Task,
}

impl Fields {
    fn mount(
        tree: &mut WidgetTree,
        parent: NodeId,
        task: Task,
    ) -> Self {
        let scroll = tree.add_child(
            parent,
            Box::new(ScrollArea::new_unwired().enable_horizontal_scrollbar(true)),
            None,
            0,
        );
        tree.set_flex(scroll, FlexParams::flexible(1.0));
        let content = tree.add_child(scroll, Box::new(Flex::row()), None, 0);
        let group = tree.add_child(content, Box::new(GroupBox::empty("Inspector")), None, 0);
        let root = tree.add_child(group, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        tree.replace_widget_only(
            group,
            Box::new(
                GroupBox::new(root, "Inspector")
                    .with_padding(GROUP_PADDING)
                    .with_label_size(13.0),
            ),
        );
        // Once the columns have wrapped, scroll a viewport narrower than one field.
        tree.set_flex(
            group,
            FlexParams::new(1.0, 0.0, MIN_FIELD_COLUMN_WIDTH + 2.0 * GROUP_PADDING),
        );
        mounted_mut::<ScrollArea>(tree, scroll).wire_content(content);
        Self::mount_controls(tree, root, task)
    }

    fn mount_controls(tree: &mut WidgetTree, root: NodeId, task: Task) -> Self {
        let values = FormValues::new(task.id);

        let completed_writer = values.completed.writer();
        let mut completed = Checkbox::new().with_label("Completed");
        completed.set_checked(task.completed);
        let completed = tree.add_child(root, Box::new(completed.on_toggle_changed(move |value| {
            completed_writer.set(value);
        })), None, 0);

        tree.add_child(root, Box::new(Label::new("Name")), None, 0);
        let name_writer = values.name.writer();
        let mut name = TextField::new().with_text(&task.title).with_enabled(!task.completed);
        name.set_on_change(move |text| name_writer.set(text.to_owned()));
        let name = tree.add_child(root, Box::new(name), None, 0);

        let classification = field_row(tree, root);
        let project_column = field_column(tree, classification, "Project");
        let project_writer = values.project.writer();
        let mut project = choice(
            ProjectId::ALL.map(|project| project.name().into()).to_vec(),
            task.project as usize,
        );
        project.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(project) = ProjectId::ALL.get(id.raw() as usize)
            {
                project_writer.set(*project);
            }
        });
        let project = tree.add_child(project_column, Box::new(project), None, 0);
        let priority_column = field_column(tree, classification, "Priority");
        let priority_writer = values.priority.writer();
        let mut priority = choice(
            Priority::ALL
                .map(|priority| priority.name().into())
                .to_vec(),
            task.priority as usize,
        );
        priority.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(priority) = Priority::ALL.get(id.raw() as usize)
            {
                priority_writer.set(*priority);
            }
        });
        let priority = tree.add_child(priority_column, Box::new(priority), None, 0);
        if task.completed {
            for node in [project, priority] {
                tree.request_widget_enabled(node, false)
                    .expect("mounted inspector Choice availability");
            }
        }

        let schedule = field_row(tree, root);
        let due_column = field_column(tree, schedule, "Due date");
        let estimate_column = field_column(tree, schedule, "Estimate (min)");
        // Schedule controls reserve their real intrinsic widths instead of the
        // wider classification-field minimum. A complete field still wraps.
        for column in [due_column, estimate_column] {
            tree.set_flex(column, FlexParams::new(1.0, 0.0, 0.0));
        }
        let date_writer = values.date.writer();
        let date = DateTimePicker::new(date_selection(task.due))
            .expect("date mode")
            .with_enabled(!task.completed)
            .on_commit(move |selection| {
                if let DateTimeSelection::Date(date) = selection {
                    let value =
                        NaiveDate::from_ymd_opt(date.year, date.month.into(), date.day.into())
                            .expect("checked picker date");
                    date_writer.set(value);
                }
            });
        let date = tree.add_child(due_column, Box::new(date), None, 0);
        let estimate_writer = values.estimate.writer();
        let mut estimate = SpinBox::new()
            .with_min(0)
            .with_max(1440)
            .with_step(15)
            .with_value(i64::from(task.estimate))
            .on_value_changed(move |value| {
                estimate_writer.set(u16::try_from(value).expect("bounded minute estimate"));
            });
        estimate.set_disabled(task.completed);
        let estimate = tree.add_child(estimate_column, Box::new(estimate), None, 0);
        let color_column = tree.add_child(schedule, Box::new(Flex::column().with_spacing(3.0)), None, 0);
        tree.add_child(color_column, Box::new(Label::new("Color")), None, 0);
        let color_writer = values.color.writer();
        let mut color = ColorPickerField::new()
            .with_color(task_color(&task))
            .with_enabled(!task.completed);
        color.set_on_committed(move |color| {
            color_writer.set([color.r, color.g, color.b].map(srgb_byte));
        });
        let color = tree.add_child(color_column, Box::new(color), None, 0);

        tree.add_child(root, Box::new(Label::new("Tags")), None, 0);
        let tags = tree.add_child(root, Box::new(tags(values.tags.writer(), &task)), None, 0);
        tree.add_child(root, Box::new(Divider::horizontal()), None, 0);
        tree.add_child(
            root,
            Box::new(SectionHeader::new("Notes").with_emphasis(SectionHeaderEmphasis::Subtle)),
            None,
            0,
        );
        let notes = tree.add_child(root, Box::new(notes(values.notes.writer(), &task)), None, 0);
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
        if old.title != task.title && mounted_mut::<TextField>(tree, self.name).text() != task.title {
            mounted_mut::<TextField>(tree, self.name).set_text(&task.title);
            tree.mark_layout_dirty(self.name);
        }
        if old.completed != task.completed {
            mounted_mut::<Checkbox>(tree, self.completed).set_checked(task.completed);
            tree.mark_paint_dirty(self.completed);
        }
        if old.color != task.color {
            mounted_mut::<ColorPickerField>(tree, self.color)
                .set_color(task_color(&task));
            tree.mark_paint_dirty(self.color);
        }
        if old.due != task.due {
            mounted_mut::<DateTimePicker>(tree, self.date).set_value(date_selection(task.due)).expect("date mode");
            tree.mark_paint_dirty(self.date);
        }
        if old.estimate != task.estimate {
            mounted_mut::<SpinBox>(tree, self.estimate).set_value(i64::from(task.estimate));
            tree.mark_paint_dirty(self.estimate);
        }
        if old.tags != task.tags && !mounted_mut::<TagInput>(tree, self.tags).committed_ids()
            .into_iter().eq(task.tags.iter().map(|id| *id as u64))
        {
            tree.replace_widget_only(self.tags, Box::new(tags(self.values.tags.writer(), &task)));
        }
        if old.notes != task.notes && mounted_mut::<TextArea>(tree, self.notes).text() != task.notes {
            tree.replace_widget_only(self.notes, Box::new(notes(self.values.notes.writer(), &task)));
        }
        if old.completed != task.completed {
            for node in [self.name, self.project, self.priority, self.color,
                self.date, self.estimate, self.tags, self.notes]
            {
                tree.request_widget_enabled(node, !task.completed)
                    .expect("mounted inspector field availability");
            }
        }
        self.projected = task;
    }
}

pub(crate) struct TaskForm {
    pub(crate) root: NodeId,
    actions: Option<NodeId>,
    fields: Fields,
    revision: u64,
    pending_revision: u64,
}

impl TaskForm {
    pub(crate) fn sync_choices(
        &mut self,
        cx: &mut ScreenContext<'_>,
    ) -> Result<(), CompositeEditOutcome> {
        let tree = cx
            .tree
            .as_deref_mut()
            .ok_or(CompositeEditOutcome::Unavailable)?;
        let task = &self.fields.projected;
        let choices = [
            (
                self.fields.project,
                task.project.name(),
                ProjectId::ALL.map(|value| value.name()).to_vec(),
            ),
            (
                self.fields.priority,
                task.priority.name(),
                Priority::ALL.map(|value| value.name()).to_vec(),
            ),
        ];
        let mut requests = Vec::new();
        for (node, caption, labels) in choices {
            if mounted_mut::<ComboBox>(tree, node).input_text() == caption {
                continue;
            }
            let host = tree
                .widget_id_for_node(node)
                .ok_or(CompositeEditOutcome::Retired)?;
            requests.push((
                host,
                ComboBoxCellEditorSpec {
                    current_value: caption.into(),
                    options: labels
                        .into_iter()
                        .map(|label| (label.into(), label.into()))
                        .collect(),
                },
            ));
        }
        if requests.is_empty() {
            self.revision = self.pending_revision;
            return Ok(());
        }
        cx.with_composite_editors(|owner| {
            for (host, spec) in requests {
                let id = owner.resolve(host)?;
                let reply = owner.sync_combo_box(&id, spec);
                if !reply.applied() {
                    return Err(reply.outcome);
                }
            }
            Ok(())
        })??;
        self.revision = self.pending_revision;
        Ok(())
    }

    pub(crate) fn mount(
        tree: &mut WidgetTree,
        parent: NodeId,
        model: &Rc<RefCell<Planner>>,
        id: TaskId,
    ) -> Self {
        let planner = model.borrow();
        let task = planner.draft(id).expect("selected task").clone();
        let revision = planner.editor_revision();
        drop(planner);
        let root = tree.add_child(
            parent,
            Box::new(Flex::column().with_padding(EdgeInsets::all(2.0))),
            None,
            0,
        );
        let fields = Fields::mount(tree, root, task);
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
    ) -> Option<[NodeId; 2]> {
        if !has_draft {
            if let Some(actions) = self.actions.take() {
                tree.remove_node(actions);
            }
            return None;
        }
        if self.actions.is_some() {
            return None;
        }
        let actions = tree.add_child(
            self.fields.root,
            Box::new(
                Flex::row()
                    .with_spacing(6.0)
                    .with_align_items(Alignment::Center)
                    .with_wrap(),
            ),
            None,
            0,
        );
        let buttons = buttons().map(|button| tree.add_child(actions, Box::new(button), None, 0));
        tree.add_child(actions, Box::new(Label::new("Unapplied edits")), None, 0);
        self.actions = Some(actions);
        Some(buttons)
    }

    pub(crate) fn drain(&mut self, cx: &ScreenContext<'_>) -> FormEdits {
        self.fields.values.drain(cx)
    }

    pub(crate) fn project(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        id: TaskId,
    ) -> bool {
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
            let root = self.fields.root;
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
        let outer = form.root;
        let inner = form.fields.root;
        let group = tree.parent(inner).unwrap();
        let content = tree.parent(group).unwrap();
        let scroll = tree.parent(content).unwrap();
        let name_handle = tree.widget_handle::<TextField>(form.fields.name).unwrap();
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
        assert_eq!(tree.parent(inner), Some(group));
        assert_eq!(tree.parent(group), Some(content));
        assert_eq!(tree.parent(content), Some(scroll));
        assert!(tree.resolve_widget(&name_handle).is_err());
        let b_before = model.borrow().draft(b).unwrap().clone();
        old_name.set("late A".into());
        old_notes.set("late notes".into());
        form.drain(&cx).apply(&mut model.borrow_mut());
        assert_eq!(model.borrow().draft(b), Some(&b_before));
        assert_eq!(model.borrow().draft(a), Some(&draft));
        form.project(&mut tree, &model, a);
        assert_eq!(mounted_mut::<TextField>(&mut tree, form.fields.name).text(), "Owned A");
        assert_eq!(mounted_mut::<TextArea>(&mut tree, form.fields.notes).text(), "first\nsecond λ");
        let fresh = tree.widget_handle::<TextField>(form.fields.name).unwrap();
        let predecessor_name = form.fields.values.name.writer();
        tree.remove_node(form.root);
        let mut replacement = TaskForm::mount(&mut tree, root, &model, a);
        predecessor_name.set("later retired".into());
        let pending = replacement.drain(&cx);
        assert!(pending.edits.is_empty(),
            "the immediate predecessor cannot deliver to its remount, before model policy runs");
        pending.apply(&mut model.borrow_mut());
        assert!(tree.resolve_widget(&fresh).is_err());
        assert_eq!(model.borrow().draft(a), Some(&draft));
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
        use halcyon::core::app::{EngineTicker, layout_tree};
        use halcyon::core::layout::Constraints;
        use halcyon::core::math::Size;
        use halcyon::core::rect_authority::LayoutAuthorityGuard;
        use halcyon::platform::font_manager_text_engine::FontManagerTextEngine;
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
            tree.set_flex(form.root, FlexParams::flexible(1.0));
            let fields = [form.fields.completed, form.fields.name, form.fields.date, form.fields.estimate, form.fields.color];
            let identities = fields.map(|node| tree.widget_id_for_node(node).unwrap());
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let start = std::time::Instant::now();
            let mut ticker = EngineTicker::new(start);
            for (frame, width) in [320.0, 220.0, 320.0].into_iter().enumerate() {
                ticker.begin_frame_at(start + std::time::Duration::from_millis(frame as u64 * 16));
                {
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(Size::new(width, 620.0)),
                        &theme, &mut text, None);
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
                assert_eq!(model.borrow().task(id).unwrap(), &original);
            }
        }
    }

    #[test]
    fn color_commit_round_trips_rgb_bytes() {
        for bytes in [
            [196, 161, 106],
            [110, 145, 120],
            [100, 135, 170],
            [145, 125, 170],
            [0, 255, 128],
        ] {
            let [r, g, b] = bytes.map(|value| f32::from(value) / 255.0);
            let linear = Color::from_srgb(r, g, b, 1.0);
            assert_eq!([linear.r, linear.g, linear.b].map(srgb_byte), bytes);
        }
    }
}
