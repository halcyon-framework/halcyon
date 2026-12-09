//! Native primary-window filter draft with ordinary retained Popover controls.
//! Run: cargo run --locked --offline --example filter_popover
use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{
            FormFieldFeedback, MountError, MountScope, PopoverHandle, PopoverStatus, build, flex, form_field, open_popover, remove_mounted_flex, scroll_area,
            try_mount_flex_under, widget,
        },
        layout::{Alignment, EdgeInsets, FlexParams},
        paint::Color,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::{
        date_value::DateValue,
        form_binder::{FormBinder, ValueSlot},
    },
    prelude::{Button, Flex, Label},
    widgets::{
        checkbox::Checkbox,
        date_time_picker::{DateTimePicker, DateTimeSelection},
    },
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Filters {
    start:             DateValue,
    end:               DateValue,
    include_completed: bool,
}
#[derive(Clone, Copy)]
struct Activity {
    id:        usize,
    date:      DateValue,
    completed: bool,
}
impl Filters {
    fn matches(self, row: &Activity) -> bool {
        row.date >= self.start && row.date <= self.end && (self.include_completed || !row.completed)
    }
}
fn rows_layout() -> Flex {
    Flex::column().with_spacing(4.0).with_align_items(Alignment::Stretch)
}
fn mount_rows(scope: &mut MountScope<'_>, rows: &[Activity], command: &Rc<Cell<Option<Command>>>) -> Result<(), MountError> {
    for row in rows {
        let command = command.clone();
        let id = row.id;
        let state = if row.completed { "completed" } else { "open" };
        scope.mount(
            widget(Button::with_text(format!("Activity {id:02} · {} · {state}", row.date.to_iso8601())).on_click(move || command.set(Some(Command::Row(id)))))
                .with_flex(FlexParams::fixed(34.0)),
        )?;
    }
    Ok(())
}
#[derive(Clone, Copy)]
enum Command {
    Open,
    Apply,
    Cancel,
    Row(usize),
}
struct DraftForm {
    handle:    PopoverHandle,
    binder:    FormBinder,
    start:     ValueSlot<DateTimeSelection>,
    end:       ValueSlot<DateTimeSelection>,
    completed: ValueSlot<bool>,
    feedback:  FormFieldFeedback,
}
struct FilterScreen {
    command:         Rc<Cell<Option<Command>>>,
    trigger:         Option<WidgetHandle<Button>>,
    readout:         Option<WidgetHandle<Label>>,
    status:          Option<WidgetHandle<Label>>,
    list:            Option<WidgetHandle<Flex>>,
    rows:            Option<WidgetHandle<Flex>>,
    activities:      Vec<Activity>,
    shown:           Vec<usize>,
    list_dirty:      bool,
    body:            Option<DraftForm>,
    applied:         Filters,
    draft:           Filters,
    open_requested:  bool,
    close_requested: bool,
    error:           String,
    notice:          String,
    row:             Option<usize>,
    surface:         Color,
}
fn main() {
    let filters = Filters {
        start:             DateValue::new(2026, 12, 1).unwrap(),
        end:               DateValue::new(2026, 12, 31).unwrap(),
        include_completed: false,
    };
    App::new(AppConfig::new("Halcyon - Filter Popover").with_size(760.0, 640.0)).run(FilterScreen {
        command:         Rc::new(Cell::new(None)),
        trigger:         None,
        readout:         None,
        status:          None,
        list:            None,
        rows:            None,
        activities:      (1..=30)
            .map(|id| Activity {
                id,
                date: DateValue::new(2026, 12, id as u8).unwrap(),
                completed: id % 2 == 0,
            })
            .collect(),
        shown:           Vec::new(),
        list_dirty:      false,
        body:            None,
        applied:         filters,
        draft:           filters,
        open_requested:  false,
        close_requested: false,
        error:           String::new(),
        notice:          "Filters are not edited until you open the panel.".into(),
        row:             None,
        surface:         Color::WHITE,
    });
}
impl Screen for FilterScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.surface = cx.app.theme.colors.surfaces.level2;
        let open = self.command.clone();
        let matching: Vec<_> = self.activities.iter().copied().filter(|row| self.applied.matches(row)).collect();
        let ((trigger, ()), readout, status, (list, ((rows, ()),))) = cx
            .mount(flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(16.0))
                    .with_spacing(12.0)
                    .with_align_items(Alignment::Stretch),
                (
                    scroll_area(flex(
                        Flex::row().with_spacing(12.0),
                        (
                            widget(Button::with_text("Filters").on_click(move || open.set(Some(Command::Open))))
                                .with_flex(FlexParams::fixed(120.0))
                                .capture(),
                            widget(Label::new("Scroll the toolbar before opening · outside wheel stays blocked · drafts need Apply")),
                        ),
                    ))
                    .with_horizontal_scrollbar(true)
                    .with_flex(FlexParams::fixed(58.0)),
                    widget(Label::new("Applied filters")).capture(),
                    widget(Label::new("Ready")).capture(),
                    scroll_area(
                        flex(
                            Flex::column().with_align_items(Alignment::Stretch),
                            (flex(rows_layout(), build(|scope| mount_rows(scope, &matching, &self.command))).capture(),),
                        )
                        .capture(),
                    )
                    .with_flex(FlexParams::new(1.0, 1.0, 0.0)),
                ),
            ))
            .expect("filter screen composition");
        self.trigger = Some(trigger);
        self.readout = Some(readout);
        self.status = Some(status);
        self.list = Some(list);
        self.rows = Some(rows);
        self.shown = matching.iter().map(|row| row.id).collect();
    }
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Some(body) = &mut self.body {
            let (mut start, mut end, mut completed) = (None, None, None);
            body.binder.bind(cx, |values| {
                start = values.take(&body.start).expect("current start date");
                end = values.take(&body.end).expect("current end date");
                completed = values.take(&body.completed).expect("current completed choice");
            });
            if let Some(DateTimeSelection::Date(value)) = start {
                self.draft.start = value;
            }
            if let Some(DateTimeSelection::Date(value)) = end {
                self.draft.end = value;
            }
            if let Some(value) = completed {
                self.draft.include_completed = value;
            }
        }
        match self.command.replace(None) {
            Some(Command::Open) => {
                if self.body.as_ref().is_some_and(|b| !matches!(b.handle.status(), PopoverStatus::Closed(_))) {
                    self.close_requested = true;
                } else {
                    self.draft = self.applied;
                    self.error.clear();
                    self.open_requested = true;
                }
            }
            Some(Command::Apply) => {
                if self.draft.start > self.draft.end {
                    self.error = "Choose an end date on or after the start date.".into();
                } else {
                    self.list_dirty |= self.applied != self.draft;
                    self.applied = self.draft;
                    self.notice = "Applied the filter draft.".into();
                    self.close_requested = true;
                }
            }
            Some(Command::Cancel) => {
                self.notice = "Cancelled; applied filters are unchanged.".into();
                self.close_requested = true;
            }
            Some(Command::Row(row)) => {
                self.row = Some(row);
            }
            None => {}
        }
    }
    fn update(&mut self, tree: &mut WidgetTree) {
        if self.body.as_ref().is_some_and(|b| matches!(b.handle.status(), PopoverStatus::Closed(_))) {
            self.body = None;
        }
        if self.open_requested {
            self.open_requested = false;
            let binder = FormBinder::new();
            let start: ValueSlot<DateTimeSelection> = binder.slot();
            let end: ValueSlot<DateTimeSelection> = binder.slot();
            let completed: ValueSlot<bool> = binder.slot();
            let start_writer = start.writer();
            let end_writer = end.writer();
            let completed_writer = completed.writer();
            let start_control = DateTimePicker::new(DateTimeSelection::Date(self.draft.start))
                .unwrap()
                .with_width(240.0)
                .on_commit(move |value| start_writer.set(value));
            let end_control = DateTimePicker::new(DateTimeSelection::Date(self.draft.end))
                .unwrap()
                .with_width(240.0)
                .on_commit(move |value| end_writer.set(value));
            let checkbox = Checkbox::checked(self.draft.include_completed)
                .with_label("Include completed items")
                .on_toggle_changed(move |value| completed_writer.set(value));
            let apply = self.command.clone();
            let cancel = self.command.clone();
            let body = flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(14.0))
                    .with_spacing(8.0)
                    .with_align_items(Alignment::Stretch)
                    .with_background(self.surface),
                build(|scope| {
                    scope.mount(widget(Label::new("Filter draft")))?;
                    scope.mount(form_field("From", widget(start_control)).with_spacing(4.0))?;
                    let feedback = scope.mount(form_field("Through", widget(end_control)).with_spacing(4.0).with_feedback(""))?.1;
                    scope.mount(widget(checkbox))?;
                    scope.mount(flex(
                        Flex::row().with_spacing(8.0),
                        (
                            widget(Button::with_text("Apply").on_click(move || apply.set(Some(Command::Apply)))),
                            widget(Button::with_text("Cancel").on_click(move || cancel.set(Some(Command::Cancel)))),
                        ),
                    ))?;
                    Ok(feedback)
                }),
            );
            match open_popover(tree, self.trigger.as_ref().expect("mounted filter trigger"), body) {
                Ok((handle, feedback)) => {
                    self.body = Some(DraftForm {
                        handle,
                        binder,
                        start,
                        end,
                        completed,
                        feedback,
                    })
                }
                Err(error) => self.notice = format!("Open refused: {error}"),
            }
        }
        if self.close_requested {
            self.close_requested = false;
            if let Some(body) = &self.body {
                body.handle.close(tree);
            }
        }
        if std::mem::take(&mut self.list_dirty) {
            let matching: Vec<_> = self.activities.iter().copied().filter(|row| self.applied.matches(row)).collect();
            let shown: Vec<_> = matching.iter().map(|row| row.id).collect();
            if self.shown != shown {
                let new_rows = try_mount_flex_under::<_, Box<dyn std::error::Error>>(
                    tree,
                    self.list.as_ref().expect("mounted list content"),
                    rows_layout(),
                    |scope, root| {
                        mount_rows(scope, &matching, &self.command)?;
                        Ok(root)
                    },
                )
                .expect("matching row construction");
                remove_mounted_flex(tree, self.rows.as_ref().expect("mounted matching rows")).expect("current matching rows");
                self.rows = Some(new_rows);
                self.shown = shown;
            }
        }
        if let Some(body) = &self.body {
            if !matches!(body.handle.status(), PopoverStatus::Closed(_)) {
                body.feedback.set_error(tree, self.error.as_str()).expect("current filter validation");
            }
        }
        let caption = format!(
            "{} matching rows · {} – {} · completed: {}",
            self.shown.len(),
            self.applied.start.to_iso8601(),
            self.applied.end.to_iso8601(),
            self.applied.include_completed
        );
        tree.set_label_text(self.readout.as_ref().expect("mounted applied readout"), caption)
            .expect("current applied readout");
        tree.set_label_text(self.status.as_ref().expect("mounted status"), format!("{} · selected row: {:?}", self.notice, self.row))
            .expect("current status");
    }
    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
