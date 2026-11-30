use super::super::model::{Edit, Planner, Priority, ProjectId, TagId, Task, TaskId};
use super::super::views::mounted_mut;
use chrono::{Datelike, NaiveDate};
use halcyon::core::app::ScreenContext;
use halcyon::core::composite_text_edit::CompositeEditOutcome;
use halcyon::core::layout::{Alignment, Constraints, EdgeInsets, FlexParams, LayoutResult};
use halcyon::core::math::{RectF, Size, snap_to_physical};
use halcyon::core::paint::Color;
use halcyon::core::popup::{PopupInteractionPolicy, PopupWidthPolicy};
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::{NodeId, WidgetTree};
use halcyon::engines::cell_source::ComboBoxCellEditorSpec;
use halcyon::model::date_value::DateValue;
use halcyon::model::selection_resolver::{CommittedValue, OptionId};
use halcyon::prelude::{Button, Flex, Label, TextField};
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::checkbox::Checkbox;
use halcyon::widgets::color_picker_field::ColorPickerField;
use halcyon::widgets::combo_box::ComboBox;
use halcyon::widgets::date_time_picker::{DateTimePicker, DateTimeSelection};
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::spin_box::SpinBox;
use halcyon::widgets::tag_input::{TagEntry, TagInput, TagItem};
use halcyon::widgets::text_area::TextArea;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const INSPECTOR_HEADER_HEIGHT: f32 = 24.0;

struct InspectorHeader(WidgetInternalId);

impl WidgetDowncast for InspectorHeader {
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any { self }
}

impl Widget for InspectorHeader {
    fn id(&self) -> WidgetInternalId { self.0 }

    fn hit_testable(&self) -> bool { false }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { constraints.min_width };
        LayoutResult::fit(constraints.constrain(Size::new(width, INSPECTOR_HEADER_HEIGHT)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let theme = cx.theme;
        let sf = cx.scene.scale_factor();
        let run = cx.text_engine.shape("Inspector", theme.typography.font_size);
        cx.scene.begin_clip(rect, None);
        cx.scene.push_rect(rect, theme.colors.list.header_background, 0, None);
        cx.text_engine.draw(
            &run, snap_to_physical(rect.x, sf) + theme.list_geom.padding_x,
            rect.y + (rect.height - run.height) * 0.5, theme.colors.typography.secondary, 2, cx.scene,
        );
        let width = 1.0 / sf;
        let bottom = snap_to_physical(rect.bottom(), sf);
        cx.scene.push_rect(
            RectF::new(rect.x, bottom - width, rect.width, width),
            theme.colors.borders.strong, 1, None,
        );
        cx.scene.end_clip();
    }
}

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

fn tags(model: &Rc<RefCell<Planner>>, owner: &Rc<Cell<TaskId>>, task: &Task) -> TagInput {
    let model = Rc::clone(model);
    let owner = Rc::clone(owner);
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
            model.borrow_mut().edit(owner.get(), Edit::Tags(ids));
        })
}

fn notes(task: &Task) -> TextArea {
    TextArea::new()
        .with_placeholder("Task notes")
        .with_fixed_height(88.0)
        .with_text(&task.notes)
        .with_enabled(!task.completed)
}

struct Fields {
    root: NodeId,
    owner: Rc<Cell<TaskId>>,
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
        model: &Rc<RefCell<Planner>>,
        task: Task,
        on_completion: impl Fn(TaskId, bool) + 'static,
    ) -> Self {
        let scroll = tree.add_child(
            parent,
            Box::new(ScrollArea::new_unwired().enable_horizontal_scrollbar(true)),
            None,
            0,
        );
        tree.set_flex(scroll, FlexParams::flexible(1.0));
        let content = tree.add_child(scroll, Box::new(Flex::row()), None, 0);
        let root = tree.add_child(content, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        // Once the columns have wrapped, scroll a viewport narrower than one field.
        tree.set_flex(root, FlexParams::new(1.0, 0.0, MIN_FIELD_COLUMN_WIDTH));
        mounted_mut::<ScrollArea>(tree, scroll).wire_content(content);
        let owner = Rc::new(Cell::new(task.id));

        tree.add_child(root, Box::new(Label::new("Name")), None, 0);
        let name = tree.add_child(
            root,
            Box::new(TextField::new().with_text(&task.title).with_enabled(!task.completed)),
            None,
            0,
        );

        let classification = field_row(tree, root);
        let project_column = field_column(tree, classification, "Project");
        let project_model = Rc::clone(model);
        let project_owner = Rc::clone(&owner);
        let mut project = choice(
            ProjectId::ALL.map(|project| project.name().into()).to_vec(),
            task.project as usize,
        );
        project.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(project) = ProjectId::ALL.get(id.raw() as usize)
            {
                project_model
                    .borrow_mut()
                    .edit(project_owner.get(), Edit::Project(*project));
            }
        });
        let project = tree.add_child(project_column, Box::new(project), None, 0);
        let priority_column = field_column(tree, classification, "Priority");
        let priority_model = Rc::clone(model);
        let priority_owner = Rc::clone(&owner);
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
                priority_model
                    .borrow_mut()
                    .edit(priority_owner.get(), Edit::Priority(*priority));
            }
        });
        let priority = tree.add_child(priority_column, Box::new(priority), None, 0);
        if task.completed {
            for node in [project, priority] {
                tree.request_widget_enabled(node, false)
                    .expect("mounted inspector Choice availability");
            }
        }

        let state = field_row(tree, root);
        let completion = field_slot(tree, state, Flex::row().with_align_items(Alignment::Center));
        let completed_owner = Rc::clone(&owner);
        let mut completed = Checkbox::new().with_label("Completed");
        completed.set_checked(task.completed);
        let completed = completed.on_toggle_changed(move |value| {
            on_completion(completed_owner.get(), value);
        });
        let completed = tree.add_child(completion, Box::new(completed), None, 0);
        let color_group = field_slot(
            tree,
            state,
            Flex::row()
                .with_spacing(6.0)
                .with_align_items(Alignment::Center),
        );
        tree.add_child(color_group, Box::new(Label::new("Color")), None, 0);
        let color_model = Rc::clone(model);
        let color_owner = Rc::clone(&owner);
        let mut color = ColorPickerField::new()
            .with_color(task_color(&task))
            .with_enabled(!task.completed);
        color.set_on_committed(move |color| {
            color_model.borrow_mut().edit(
                color_owner.get(),
                Edit::Color([color.r, color.g, color.b].map(srgb_byte)),
            );
        });
        let color = tree.add_child(color_group, Box::new(color), None, 0);

        let schedule = field_row(tree, root);
        let due_column = field_column(tree, schedule, "Due date");
        let estimate_column = field_column(tree, schedule, "Estimate (min)");
        let date_model = Rc::clone(model);
        let date_owner = Rc::clone(&owner);
        let date = DateTimePicker::new(date_selection(task.due))
            .expect("date mode")
            .with_enabled(!task.completed)
            .on_commit(move |selection| {
                if let DateTimeSelection::Date(date) = selection {
                    let value =
                        NaiveDate::from_ymd_opt(date.year, date.month.into(), date.day.into())
                            .expect("checked picker date");
                    date_model
                        .borrow_mut()
                        .edit(date_owner.get(), Edit::Due(value));
                }
            });
        let date = tree.add_child(due_column, Box::new(date), None, 0);
        let estimate_model = Rc::clone(model);
        let estimate_owner = Rc::clone(&owner);
        let mut estimate = SpinBox::new()
            .with_min(0)
            .with_max(1440)
            .with_step(15)
            .with_value(i64::from(task.estimate))
            .on_value_changed(move |value| {
                estimate_model
                    .borrow_mut()
                    .edit(estimate_owner.get(), Edit::Estimate(value as u16));
            });
        estimate.set_disabled(task.completed);
        let estimate = tree.add_child(estimate_column, Box::new(estimate), None, 0);

        tree.add_child(root, Box::new(Label::new("Tags")), None, 0);
        let tags = tree.add_child(root, Box::new(tags(model, &owner, &task)), None, 0);
        tree.add_child(root, Box::new(Label::new("Notes")), None, 0);
        let notes = tree.add_child(root, Box::new(notes(&task)), None, 0);
        Self {
            root,
            owner,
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

    fn project(&mut self, tree: &mut WidgetTree, model: &Rc<RefCell<Planner>>, task: Task) {
        let old = &self.projected;
        let changed_owner = old.id != task.id;
        self.owner.set(task.id);
        if changed_owner || mounted_mut::<TextField>(tree, self.name).text() != task.title {
            mounted_mut::<TextField>(tree, self.name).set_text(&task.title);
            tree.mark_layout_dirty(self.name);
        }
        if old.completed != task.completed || changed_owner {
            mounted_mut::<Checkbox>(tree, self.completed).set_checked(task.completed);
            tree.mark_paint_dirty(self.completed);
        }
        if old.color != task.color || changed_owner {
            mounted_mut::<ColorPickerField>(tree, self.color)
                .set_color(task_color(&task));
            tree.mark_paint_dirty(self.color);
        }
        let date = mounted_mut::<DateTimePicker>(tree, self.date);
        let due = date_selection(task.due);
        if date.value() != due {
            date.set_value(due).expect("date mode");
            tree.mark_paint_dirty(self.date);
        }
        let estimate = mounted_mut::<SpinBox>(tree, self.estimate);
        if estimate.value() != i64::from(task.estimate) {
            estimate.set_value(i64::from(task.estimate));
            tree.mark_paint_dirty(self.estimate);
        }
        let current_tags = mounted_mut::<TagInput>(tree, self.tags).committed_ids();
        if changed_owner
            || !current_tags
                .into_iter()
                .eq(task.tags.iter().map(|id| *id as u64))
        {
            tree.replace_widget_only(self.tags, Box::new(tags(model, &self.owner, &task)));
        }
        if mounted_mut::<TextArea>(tree, self.notes).text() != task.notes {
            tree.replace_widget_only(self.notes, Box::new(notes(&task)));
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
}

impl TaskForm {
    pub(crate) fn sync_choices(
        &self,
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
        })?
    }

    pub(crate) fn mount(
        tree: &mut WidgetTree,
        parent: NodeId,
        model: &Rc<RefCell<Planner>>,
        id: TaskId,
        on_completion: impl Fn(TaskId, bool) + 'static,
    ) -> Self {
        let planner = model.borrow();
        let task = planner.draft(id).expect("selected task").clone();
        let revision = planner.editor_revision();
        drop(planner);
        let root = tree.add_child(parent, Box::new(Flex::column()), None, 0);
        let header = tree.add_child(root, Box::new(InspectorHeader(WidgetInternalId::new())), None, 0);
        tree.set_flex(header, FlexParams::fixed(INSPECTOR_HEADER_HEIGHT));
        let form = tree.add_child(
            root,
            Box::new(Flex::column().with_padding(EdgeInsets {
                top: 2.0,
                right: 6.0,
                bottom: 2.0,
                left: 6.0,
            })),
            None,
            0,
        );
        tree.set_flex(form, FlexParams::flexible(1.0));
        let fields = Fields::mount(tree, form, model, task, on_completion);
        Self {
            root,
            actions: None,
            fields,
            revision,
        }
    }

    pub(crate) fn project_actions(
        &mut self,
        tree: &mut WidgetTree,
        has_draft: bool,
        buttons: impl FnOnce() -> [Button; 2],
    ) {
        if !has_draft {
            if let Some(actions) = self.actions.take() {
                tree.remove_node(actions);
            }
            return;
        }
        if self.actions.is_some() {
            return;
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
        for button in buttons() {
            tree.add_child(actions, Box::new(button), None, 0);
        }
        tree.add_child(actions, Box::new(Label::new("Unapplied edits")), None, 0);
        self.actions = Some(actions);
    }

    pub(crate) fn capture_edits(&self, tree: &mut WidgetTree, model: &mut Planner) {
        if self.fields.projected.completed {
            return;
        }
        let id = self.fields.owner.get();
        let name = mounted_mut::<TextField>(tree, self.fields.name).text();
        if model.draft(id).is_some_and(|task| task.title != name) {
            model.edit(id, Edit::Title(name.into()));
        }
        let notes = mounted_mut::<TextArea>(tree, self.fields.notes).text();
        if model.draft(id).is_some_and(|task| task.notes != notes) {
            model.edit(id, Edit::Notes(notes.into()));
        }
    }

    pub(crate) fn project(
        &mut self,
        tree: &mut WidgetTree,
        model: &Rc<RefCell<Planner>>,
        id: TaskId,
    ) {
        let planner = model.borrow();
        let revision = planner.editor_revision();
        if self.revision == revision {
            return;
        }
        self.revision = revision;
        let task = planner.draft(id).expect("selected task").clone();
        drop(planner);
        if self.fields.projected.id != task.id
            && let Some(actions) = self.actions.take()
        {
            tree.remove_node(actions);
        }
        self.fields.project(tree, model, task);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
