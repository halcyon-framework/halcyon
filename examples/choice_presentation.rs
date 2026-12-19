//! HAL-421 passive marked choices and independent associated actions.
//! Run with `cargo run --locked --example choice_presentation`.
use choice_framework::{
    core::{
        app::{App, AppConfig, Screen, ScreenFrameContext},
        composition::{
            ChoiceAction, ChoiceActionCandidate, ChoiceActionOccurrence, ChoiceActionPopover, ChoiceActionRow, ChoicePopoverRequest, PopoverStatus,
            choice_action_popover, flex, toolbar, toolbar_group, widget,
        },
        icon::IconId,
        layout::{Alignment, EdgeInsets, FlexParams},
        paint::Color,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    model::selection_resolver::{CommitSource, CommittedValue, OptionId, RejectionReason, ResolverDecision, ResolverHandle, ResolverInput, SelectionResolver},
    prelude::{Button, Flex, Label},
    widgets::{
        combo_box::{ChoiceItemPresentation, ChoiceMark, ChoiceMarkPayload, ChoiceMarkPlacement, ComboBox},
        toolbar::{Toolbar, ToolbarGroup},
    },
};
use halcyon as choice_framework;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SubjectAction {
    TogglePin,
}

#[derive(Clone)]
pub(crate) struct Subject {
    pub(crate) id:                OptionId,
    label:                        &'static str,
    name:                         &'static str,
    color:                        Color,
    pub(crate) pinned:            bool,
    pub(crate) selection_enabled: bool,
    pub(crate) action_enabled:    bool,
    pub(crate) accepts_value:     bool,
    pub(crate) action_count:      usize,
}

pub(crate) struct ChoiceModel {
    pub(crate) subjects:          Vec<Subject>,
    pub(crate) passive:           OptionId,
    pub(crate) associated:        OptionId,
    pub(crate) passive_commits:   usize,
    pub(crate) value_writes:      usize,
    pub(crate) secondary_effects: usize,
    pub(crate) refusals:          usize,
    projection_dirty:             bool,
    rows_dirty:                   bool,
    readout_dirty:                bool,
}

struct PreparedChoice {
    option:  OptionId,
    changed: bool,
}

impl ChoiceModel {
    fn new() -> Self {
        let names = ["Sky", "Forest", "Amber", "Archive", "Ocean", "Rose", "Slate", "Lime", "Plum", "Copper"];
        let colors = [
            0x4889e8, 0x36966a, 0xd7a13a, 0x90959c, 0x388cb0, 0xc85971, 0x63758c, 0x80a542, 0x9a6fba, 0xba7952,
        ];
        let subjects = names
            .into_iter()
            .zip(colors)
            .enumerate()
            .map(|(index, (name, color))| Subject {
                id: OptionId::from_raw(index as u64 + 1),
                label: "Preset",
                name,
                color: Color::from_hex(color),
                pinned: false,
                selection_enabled: index != 2,
                action_enabled: index != 1,
                accepts_value: index != 3,
                action_count: 0,
            })
            .collect();
        Self {
            subjects,
            passive: OptionId::from_raw(2),
            associated: OptionId::from_raw(2),
            passive_commits: 0,
            value_writes: 0,
            secondary_effects: 0,
            refusals: 0,
            projection_dirty: false,
            rows_dirty: false,
            readout_dirty: true,
        }
    }

    fn subject(&self, id: OptionId) -> Option<&Subject> {
        self.subjects.iter().find(|subject| subject.id == id)
    }

    fn name(&self, id: OptionId) -> &str {
        self.subject(id).map_or("Unavailable", |subject| subject.name)
    }

    fn set_passive_projection(&self, combo: &mut ComboBox) {
        let items: Vec<_> = self.subjects.iter().map(|row| (row.id, row.label)).collect();
        let presentations: Vec<_> = self
            .subjects
            .iter()
            .map(|row| {
                (
                    row.id,
                    ChoiceItemPresentation::new(vec![
                        ChoiceMark::decorative(ChoiceMarkPlacement::Leading, ChoiceMarkPayload::Icon(IconId::FOLDER)),
                        ChoiceMark::meaningful(ChoiceMarkPlacement::Leading, ChoiceMarkPayload::Swatch(row.color), format!("{} color", row.name)).unwrap(),
                        ChoiceMark::meaningful(ChoiceMarkPlacement::Trailing, ChoiceMarkPayload::Status(row.name.into()), row.name).unwrap(),
                        ChoiceMark::meaningful(
                            ChoiceMarkPlacement::Trailing,
                            ChoiceMarkPayload::Icon(if row.pinned { IconId::CHECK } else { IconId::CLOSE }),
                            if row.pinned { "Pinned" } else { "Not pinned" },
                        )
                        .unwrap(),
                    ]),
                )
            })
            .collect();
        combo
            .set_projection_with_presentations(&items, &presentations, None, 2, 6)
            .expect("valid application option projection");
    }

    fn candidate(&self) -> ChoiceActionCandidate<SubjectAction> {
        ChoiceActionCandidate::new(
            self.subjects
                .iter()
                .map(|row| ChoiceActionRow {
                    option:  row.id,
                    name:    format!("{} · {}", row.label, row.name),
                    enabled: row.selection_enabled,
                    actions: vec![ChoiceAction {
                        action:  SubjectAction::TogglePin,
                        name:    if !row.action_enabled {
                            "Pin locked"
                        } else if row.pinned {
                            "Unpin"
                        } else {
                            "Pin"
                        }
                        .into(),
                        enabled: row.action_enabled,
                    }],
                })
                .collect(),
            Some(self.associated),
        )
        .expect("valid application choice projection")
    }

    fn prepare(&self, option: OptionId) -> Option<PreparedChoice> {
        let subject = self.subject(option)?;
        if !subject.selection_enabled || !subject.accepts_value {
            return None;
        }
        Some(PreparedChoice {
            option,
            changed: self.associated != option,
        })
    }

    fn publish(&mut self, prepared: PreparedChoice) {
        if prepared.changed {
            self.associated = prepared.option;
            self.value_writes += 1;
            self.readout_dirty = true;
        }
    }

    fn toggle_pin(&mut self, subject: OptionId, action: SubjectAction) -> bool {
        let Some(row) = self.subjects.iter_mut().find(|row| row.id == subject) else {
            return false;
        };
        if !row.action_enabled {
            return false;
        }
        match action {
            SubjectAction::TogglePin => row.pinned = !row.pinned,
        }
        row.action_count += 1;
        self.secondary_effects += 1;
        self.projection_dirty = true;
        self.readout_dirty = true;
        true
    }

    pub(crate) fn reverse_offers(&mut self) {
        self.subjects.reverse();
        self.projection_dirty = true;
        self.rows_dirty = true;
    }
}

struct OfferedSelection;
impl SelectionResolver for OfferedSelection {
    fn resolve(&self, input: &ResolverInput<'_>) -> ResolverDecision {
        if input.commit_source == CommitSource::Selection
            && let Some(id) = input.highlighted_id
            && input.options.iter().any(|entry| entry.id == id)
        {
            ResolverDecision::Commit(CommittedValue::ExistingOption(id))
        } else {
            ResolverDecision::Reject(RejectionReason::NoMatch)
        }
    }
}

pub(crate) struct MountedChoices {
    pub(crate) passive: WidgetHandle<ComboBox>,
    pub(crate) trigger: ChoiceActionPopover,
    pub(crate) reverse: WidgetHandle<Button>,
    pub(crate) body:    Option<ChoiceActionOccurrence<SubjectAction>>,
    passive_readout:    WidgetHandle<Label>,
    associated_readout: WidgetHandle<Label>,
    action_readout:     WidgetHandle<Label>,
}

pub(crate) struct ChoiceState {
    pub(crate) model:   ChoiceModel,
    pub(crate) mounted: Option<MountedChoices>,
}

pub(crate) struct ChoicePresentationScreen {
    pub(crate) state: Rc<RefCell<ChoiceState>>,
    commits:          Rc<RefCell<VecDeque<CommittedValue>>>,
    reverse:          Rc<Cell<usize>>,
}

impl ChoicePresentationScreen {
    pub(crate) fn new() -> Self {
        Self {
            state:   Rc::new(RefCell::new(ChoiceState {
                model:   ChoiceModel::new(),
                mounted: None,
            })),
            commits: Rc::new(RefCell::new(VecDeque::new())),
            reverse: Rc::new(Cell::new(0)),
        }
    }
}

impl Screen for ChoicePresentationScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut state = self.state.borrow_mut();
        let mut combo = ComboBox::new(ResolverHandle::new(OfferedSelection));
        combo.set_text_input_enabled(false);
        state.model.set_passive_projection(&mut combo);
        combo.set_display_selection(Some(state.model.passive), "Preset".into()).unwrap();
        let commits = self.commits.clone();
        combo.set_on_committed(move |value| commits.borrow_mut().push_back(value.clone()));
        let reverse = self.reverse.clone();
        let caption = format!("Preset · {}  ▾", state.model.name(state.model.associated));
        let theme = &cx.app.theme;
        let toolbar_extent = theme.geometry.button.height + 2.0 * theme.padding.s + theme.scrollbar_geom.thickness + theme.scrollbar_geom.hit_expansion;
        let ((passive, trigger, reverse), passive_readout, associated_readout, action_readout, ()) = cx
            .mount(flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(12.0))
                    .with_spacing(12.0)
                    .with_align_items(Alignment::Stretch)
                    .with_background(cx.app.theme.colors.surfaces.base0),
                (
                    toolbar(
                        Toolbar::new(),
                        (
                            toolbar_group(
                                ToolbarGroup::new().with_spacing(6.0),
                                (widget(Label::new("Passive")), widget(combo).with_flex(FlexParams::fixed(224.0)).capture()),
                            ),
                            toolbar_group(
                                ToolbarGroup::new().with_spacing(6.0),
                                (widget(Label::new("Actions")), choice_action_popover(caption).with_flex(FlexParams::fixed(172.0))),
                            ),
                            widget(Button::with_text("Reverse order").on_click(move || reverse.set(reverse.get() + 1))).capture(),
                        ),
                    )
                    .with_flex(FlexParams::fixed(toolbar_extent)),
                    widget(Label::new("")).capture(),
                    widget(Label::new("")).capture(),
                    widget(Label::new("")).capture(),
                    widget(Label::new("Select a preset or pin an independent subject.")),
                ),
            ))
            .expect("choice presentation toolbar");
        let (((), passive), ((), trigger), reverse) = (passive, trigger, reverse);
        state.mounted = Some(MountedChoices {
            passive,
            trigger,
            reverse,
            body: None,
            passive_readout,
            associated_readout,
            action_readout,
        });
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let mut state = self.state.borrow_mut();
        let ChoiceState { model, mounted } = &mut *state;
        let Some(mounted) = mounted.as_mut() else { return };
        let mut committed = false;
        while let Some(value) = self.commits.borrow_mut().pop_front() {
            if let CommittedValue::ExistingOption(id) = value
                && model.subject(id).is_some()
            {
                model.passive = id;
                model.passive_commits += 1;
                model.readout_dirty = true;
                committed = true;
            }
        }
        if committed {
            tree.update_widget(&mounted.passive, |combo, _| {
                combo.take_committed();
            })
            .unwrap();
        }
        for _ in 0..self.reverse.replace(0) {
            model.reverse_offers();
        }

        if let Some(mut body) = mounted.body.take() {
            while let Some(request) = body.take_request() {
                match request {
                    ChoicePopoverRequest::Select(request) => {
                        if request.admitted(tree) {
                            if let Some(prepared) = model.prepare(request.option()) {
                                if request.accept_close(tree) {
                                    model.publish(prepared);
                                }
                            } else {
                                model.refusals += 1;
                                model.readout_dirty = true;
                            }
                        }
                    }
                    ChoicePopoverRequest::Action(request) => {
                        if model.subject(request.subject()).is_some_and(|subject| subject.action_enabled)
                            && let Some((id, action)) = request.into_admitted_action(tree)
                            && model.toggle_pin(id, action)
                        {
                            let subject = model.subject(id).unwrap();
                            if let Some(button) = body.rows().iter().find(|row| row.option == id)
                                .and_then(|row| row.actions.iter().find(|(identity, _)| *identity == action).map(|(_, button)| button))
                            {
                                let caption = if subject.pinned { "Unpin" } else { "Pin" };
                                tree.update_widget(button, |button, effects| {
                                    button.text = Some(caption.into());
                                    effects.invalidate_layout();
                                })
                                .ok();
                            }
                        }
                    }
                }
            }
            if !matches!(body.handle().status(), PopoverStatus::Closed(_)) {
                if model.rows_dirty {
                    match body.handle().status() {
                        PopoverStatus::Open => {
                            if let Err(error) = body.replace_rows(tree, model.candidate()) {
                                tracing::warn!(%error, "choice row replacement refused");
                                body.handle().close(tree);
                            }
                        }
                        PopoverStatus::Pending => { body.handle().close(tree); }
                        PopoverStatus::Closed(_) => {}
                    }
                }
                mounted.body = Some(body);
            }
        }
        model.rows_dirty = false;
        while mounted.trigger.take_open_request() {
            if let Some(body) = &mounted.body {
                body.handle().close(tree);
            } else if let Ok(body) = mounted.trigger.open(tree, model.candidate(), 324.0, 190.0) {
                mounted.body = Some(body);
            }
        }
        if model.projection_dirty {
            tree.update_widget(&mounted.passive, |combo, effects| {
                model.set_passive_projection(combo);
                effects.invalidate_layout();
            })
            .unwrap();
            model.projection_dirty = false;
        }
        if model.readout_dirty {
            model.readout_dirty = false;
            mounted
                .trigger
                .set_caption(tree, format!("Preset · {}  ▾", model.name(model.associated)))
                .unwrap();
            for (handle, text) in [
                (&mounted.passive_readout, format!("Passive preset: {}  ·  commits {}", model.name(model.passive), model.passive_commits)),
                (&mounted.associated_readout, format!("Associated preset: {}  ·  value writes {}", model.name(model.associated), model.value_writes)),
                (&mounted.action_readout, format!("Pins changed: {}  ·  refused choices: {}", model.secondary_effects, model.refusals)),
            ] {
                tree.update_widget(handle, |label, effects| {
                    label.set_text(text);
                    effects.invalidate_layout();
                })
                .unwrap();
            }
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

fn main() {
    App::new(AppConfig::new("Halcyon - Choice Presentation").with_size(820.0, 520.0)).run(ChoicePresentationScreen::new());
}

#[cfg(test)]
#[path = "choice_presentation/tests.rs"]
mod tests;
