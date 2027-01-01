//! Shared ordinary controls and checked retained projections for the five sheets.

mod feedback;
mod form_rows;
mod slider_rows;
mod tabs;

pub(super) use feedback::{message_band, mount_message_band};
pub(super) use form_rows::{FormRows, put as put_control};

pub(super) fn form_caption(text: &str) -> halcyon::widgets::form_row::FormCaption {
    halcyon::widgets::form_row::FormCaption::new(text).expect("authored single-line form caption")
}

pub(super) use slider_rows::recipe as slider_number_content;

use halcyon::{
    core::{
        appearance::ButtonTone,
        layout::FlexParams,
        paragraph::TextAlign,
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{CommittedValue, OptionId, ResolverHandle},
    },
    widgets::{
        button::Button,
        checkbox::Checkbox,
        combo_box::ComboBox,
        label::{Label, LabelColorRole},
        segmented_control::{Segment, SegmentedControl},
        slider::Slider,
        spin_box::SpinBox,
        switch::Switch,
        text_area::TextArea,
        text_field::TextField,
    },
};

use super::{
    commands::{Actions, Command, click},
    model::{FieldKey, Group, Model, Rule, Shared, Value},
};

pub(super) type Projection = Box<dyn FnMut(&mut WidgetTree, &Model)>;
pub(super) type ChoiceRequest = (WidgetHandle<ComboBox>, halcyon::engines::cell_source::ComboBoxCellEditorSpec);
pub(super) type ChoiceProjection = Box<dyn Fn(&WidgetTree, &Model) -> Option<ChoiceRequest>>;
pub(super) type ChoiceSelectionProjection = Box<dyn Fn(&WidgetTree, &Model) -> Option<(WidgetHandle<ComboBox>, OptionId)>>;
pub(super) type ThemeProjection = Box<dyn FnMut(&mut WidgetTree, &halcyon::core::theme::Theme, &Model)>;

/// One application-owned ordinal/identity mapping for a copied menu offer.
pub(super) struct MenuChoiceOffer {
    entries:  Vec<(OptionId, String)>,
    capacity: usize,
}

impl MenuChoiceOffer {
    pub fn id(&self, ordinal: usize) -> OptionId {
        self.entries[ordinal].0
    }
    pub fn ordinal(&self, id: OptionId) -> Option<usize> {
        self.entries.iter().position(|(offered, _)| *offered == id)
    }
    fn caption(&self, ordinal: usize) -> &str {
        &self.entries[ordinal].1
    }
}

pub(super) struct MenuChoiceBinding {
    pub control: WidgetHandle<ComboBox>,
    pub offer:   std::rc::Rc<MenuChoiceOffer>,
}

#[test]
fn control_room_retained_lists_menu_offer_uses_sparse_ids_and_actual_capacity() {
    use halcyon::widgets::combo_box::ChoiceMenuRow;
    let rows = [
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(90),
            label:    "Same caption",
            trailing: None,
        },
        ChoiceMenuRow::Separator,
        ChoiceMenuRow::Unavailable { label: "Unavailable" },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(700),
            label:    "Same caption",
            trailing: None,
        },
    ];
    let shared = Model::shared(super::model::Page::Anatomy);
    let actions: Actions = std::rc::Rc::new(|_| {});
    let mut ui = Ui::default();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(halcyon::widgets::flex::Flex::column()), None, 0);

    let binding = Fields {
        shared:  &shared,
        actions: &actions,
        ui:      &mut ui,
        group:   Group::Session,
    }
    .menu_choice(&mut tree, root, "test.sparse.menu", &rows, OptionId::from_raw(700));

    assert_eq!(binding.offer.capacity, 3, "unavailable rows consume capacity; separators do not");
    assert_eq!(binding.offer.ordinal(OptionId::from_raw(700)), Some(1));
    assert_eq!(binding.offer.ordinal(OptionId::from_raw(1)), None);
    assert_eq!(binding.offer.id(0), OptionId::from_raw(90));
    assert_eq!(shared.lock().unwrap().fields[&FieldKey("test.sparse.menu")].value.choice(), 1);
    assert_eq!(tree.read_widget(&binding.control, |combo| combo.selected_option()).unwrap(), Some(OptionId::from_raw(700)));
}

pub(super) fn choice_policy() -> halcyon::core::popup::PopupInteractionPolicy {
    halcyon::core::popup::PopupInteractionPolicy {
        width: halcyon::core::popup::PopupWidthPolicy::MatchTrigger,
    }
}

#[derive(Default)]
pub(super) struct Ui {
    pub panes:               super::compose::panes::Panes,
    pub projections:         Vec<Projection>,
    presentations:           Vec<Box<dyn FnMut(&mut WidgetTree)>>,
    tab_bindings:            Vec<tabs::TabBinding>,
    next_radio_group:        u32,
    pub menus:               Vec<(halcyon::model::dropdown_menu::SelectionSink, Vec<Command>)>,
    pub point_table:         Option<std::rc::Rc<halcyon::core::composition::ListViewMount<super::data::PointSource>>>,
    pub equipment_tree:      Option<std::rc::Rc<halcyon::core::composition::TreeViewMount>>,
    pub point_presentations: Option<std::rc::Rc<std::cell::RefCell<super::data::paint::Prepared>>>,
    pub column_menu:         Option<WidgetHandle<halcyon::widgets::dropdown_menu::DropdownMenu>>,
    pub columns:             Vec<(halcyon::widgets::tabular_view::column::ColumnId, String)>,
    pub choices:             Vec<ChoiceProjection>,
    pub choice_selections:   Vec<ChoiceSelectionProjection>,
    pub theme:               Vec<ThemeProjection>,
}

impl Ui {
    /// Withhold an overlapping retained branch, including its focus and hits,
    /// through the ordinary retained page owner while the real menu presents.
    pub fn while_popup_closed(&mut self, tree: &mut WidgetTree, parent: NodeId, params: FlexParams, visible: impl Fn(&WidgetTree) -> bool + 'static) -> NodeId {
        let present = std::rc::Rc::new(std::cell::Cell::new(true));
        let read = present.clone();
        let slot = super::compose::put(tree, parent, halcyon::widgets::retained_slot::RetainedSlot::new().with_visibility(move || read.get()), params);
        let root = tree.resolve_widget(&slot).expect("retained list slot");
        self.presentations.push(Box::new(move |tree| {
            let next = !visible(tree);
            if present.replace(next) != next {
                tree.update_widget(&slot, |_, effects| effects.invalidate_layout())
                    .expect("retained list visibility");
            }
        }));
        root
    }

    pub fn observe_presentations(&mut self, tree: &mut WidgetTree) {
        for observe in &mut self.presentations {
            observe(tree);
        }
    }

    pub fn tabs(&mut self, tree: &mut WidgetTree, parent: NodeId, key: FieldKey, count: usize, initial: usize) -> Vec<NodeId> {
        let active = std::rc::Rc::new(std::cell::Cell::new(initial));
        let handle = super::compose::put(tree, parent, halcyon::widgets::tab_switcher::TabSwitcher::new(active.clone()), FlexParams::new(1.0, 1.0, 1.0));
        let root = tree.resolve_widget(&handle).expect("retained tab content");
        let mut pages = Vec::new();
        let mut slots = Vec::new();
        for index in 0..count {
            let selected = active.clone();
            let page = super::compose::put(
                tree,
                root,
                halcyon::widgets::retained_slot::RetainedSlot::new().with_visibility(move || selected.get() == index),
                FlexParams::default(),
            );
            pages.push(tree.resolve_widget(&page).expect("tab page identity"));
            slots.push(page);
        }
        self.projections.push(Box::new(move |tree, model| {
            let next = model.fields[&key].value.choice();
            if active.replace(next) != next {
                for slot in &slots {
                    tree.update_widget(slot, |_, effects| effects.invalidate_layout())
                        .expect("tab branch visibility");
                }
                tree.update_widget(&handle, |_, effects| effects.invalidate_layout())
                    .expect("retained tab choice");
            }
        }));
        pages
    }

    pub fn project(&mut self, tree: &mut WidgetTree, model: &Model) {
        for project in &mut self.projections {
            project(tree, model);
        }
    }

    pub fn choice_requests(&self, tree: &WidgetTree, model: &Model) -> Vec<ChoiceRequest> {
        self.choices.iter().filter_map(|project| project(tree, model)).collect()
    }

    pub fn choice_selection_requests(&self, tree: &WidgetTree, model: &Model) -> Vec<(WidgetHandle<ComboBox>, OptionId)> {
        self.choice_selections.iter().filter_map(|project| project(tree, model)).collect()
    }

    pub fn project_theme(&mut self, tree: &mut WidgetTree, theme: &halcyon::core::theme::Theme, model: &Model) {
        for project in &mut self.theme {
            project(tree, theme, model);
        }
    }

    pub fn take_menu_commands(&mut self) -> Vec<Command> {
        self.menus
            .iter()
            .filter_map(|(sink, actions)| sink.take().and_then(|id| id.checked_sub(1)).and_then(|id| actions.get(id as usize)).cloned())
            .collect()
    }

    pub fn dynamic(&mut self, handle: WidgetHandle<Label>, text: impl Fn(&Model) -> String + 'static) {
        self.projections.push(Box::new(move |tree, model| {
            tree.set_label_text(&handle, text(model)).expect("the current sheet retains this label");
        }));
    }
}

pub(super) use super::{
    compose::{label, muted},
    heading::{pane_header as header, pane_header_with_controls as header_with_controls},
};
#[cfg(test)]
pub(super) const CAPTION_SIZE: f32 = 12.0;
pub(super) fn band(tree: &mut WidgetTree, parent: NodeId, text: &str) {
    super::compose::put(tree, parent, halcyon::widgets::SectionBandHeader::new(text), FlexParams::fixed(24.0));
}
pub(super) fn rule(tree: &mut WidgetTree, parent: NodeId, text: &str) {
    super::compose::put(tree, parent, halcyon::widgets::section_header::SectionHeader::new(text), FlexParams::fixed(24.0));
}
pub(super) fn button(tree: &mut WidgetTree, parent: NodeId, text: &str, actions: &Actions, command: Command) -> WidgetHandle<Button> {
    super::compose::put(tree, parent, Button::with_text(text).on_click(click(actions, command)), FlexParams::default())
}
pub(super) fn tone(tree: &mut WidgetTree, parent: NodeId, text: &str, tone: ButtonTone, actions: &Actions, command: Command) {
    super::compose::put(tree, parent, Button::with_text(text).with_tone(tone).on_click(click(actions, command)), FlexParams::default());
}
pub(super) fn icon_button(tree: &mut WidgetTree, parent: NodeId, icon: halcyon::core::icon::IconId, name: &str, actions: &Actions, command: Command) {
    use halcyon::{
        core::{
            composition::{mount, widget},
            icon::IconSize,
        },
        widgets::{button::ButtonPresentation, tooltip_host::TooltipHost},
    };
    let host = super::compose::put(tree, parent, TooltipHost::new(name), FlexParams::fixed(26.0));
    let parent = tree.resolve_widget(&host).expect("command tooltip");
    let button = Button::with_text(name)
        .try_with_icon(icon, IconSize::L)
        .expect("registered command symbol")
        .try_with_presentation(ButtonPresentation::Icon)
        .expect("named icon Button")
        .on_click(click(actions, command));
    mount(tree, parent, widget(button)).expect("ordinary named command Button");
}
pub(super) fn toolbar<C: halcyon::core::composition::Children>(tree: &mut WidgetTree, parent: NodeId, children: C) -> C::Output {
    halcyon::core::composition::mount(
        tree,
        parent,
        halcyon::core::composition::toolbar(halcyon::widgets::toolbar::Toolbar::new().with_padding(super::compose::inset(12.0, 5.0)), children)
            .with_flex(FlexParams::fixed(36.0)),
    )
    .expect("ordinary toolbar")
}

pub(super) struct Fields<'a> {
    pub shared:  &'a Shared,
    pub actions: &'a Actions,
    pub ui:      &'a mut Ui,
    pub group:   Group,
}

impl Fields<'_> {
    pub fn unit_number_with(
        &mut self,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
        prefix: &str,
        unit: &str,
        install: impl FnOnce(TextField) -> WidgetHandle<TextField>,
    ) -> WidgetHandle<TextField> {
        let key = self.register(name, Value::Number(initial), Rule::Number { min, max, decimals });
        let field = self.unit_number_control(key, prefix, unit);
        let handle = install(field);
        self.observe_number(&handle, key);
        handle
    }

    fn unit_number_control(&self, key: FieldKey, prefix: &str, unit: &str) -> TextField {
        let value = self.shared.lock().expect("joined input model").fields[&key].raw.clone();
        let sender = self.actions.clone();
        let mut field = TextField::new()
            .with_text(value)
            .with_text_align(TextAlign::Right)
            .with_input_mode(halcyon::core::text_edit_policy::TextInputMode::Decimal)
            .with_max_len(Some(16384))
            .with_affixes(halcyon::widgets::text_field::TextAffixes::new(prefix, unit).expect("authored single-line numeric labels"))
            .expect("valid numeric affixes");
        field.set_on_change(move |text| sender(Command::Text(key, text.to_owned())));
        field
    }

    fn observe_number(&mut self, handle: &WidgetHandle<TextField>, key: FieldKey) {
        let retained = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.set_text_field_text(&retained, &model.fields[&key].raw).expect("retained joined editor");
        }));
    }

    pub fn radios_with(
        &mut self,
        name: &'static str,
        options: &[&str],
        initial: usize,
        install: impl FnOnce(halcyon::widgets::radio_group_widget::RadioGroup) -> WidgetHandle<halcyon::widgets::radio_group_widget::RadioGroup>,
    ) {
        use halcyon::widgets::{
            radio_group::RadioId,
            radio_group_widget::{RadioGroup, RadioGroupId},
        };

        let key = self.register(name, Value::Choice(initial), Rule::Choice(options.len()));
        let ids: Vec<_> = (0..options.len()).map(|index| RadioId(index as u32)).collect();
        let members: Vec<_> = ids.iter().zip(options).map(|(&id, &caption)| (id, caption)).collect();
        let offered = ids.clone();
        let sender = self.actions.clone();
        self.ui.next_radio_group += 1;
        let mut radio = RadioGroup::with_labeled_options(RadioGroupId(self.ui.next_radio_group), &members)
            .with_horizontal_layout()
            .on_selection_changed(move |_, selected| {
                if let Some(index) = selected.and_then(|id| offered.iter().position(|member| *member == id)) {
                    sender(Command::Value(key, Value::Choice(index)));
                }
            });
        radio.set_selected(ids.get(self.shared.lock().expect("radio choice").fields[&key].value.choice()).copied());
        let handle = install(radio);
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&handle, |radio, effects| {
                let selected = ids.get(model.fields[&key].value.choice()).copied();
                if radio.selected() != selected {
                    radio.set_selected(selected);
                    effects.invalidate_paint();
                }
            })
            .expect("retained radio group");
        }));
    }

    pub fn recipients_with(&mut self, install: impl FnOnce(halcyon::widgets::tag_input::TagInput) -> WidgetHandle<halcyon::widgets::tag_input::TagInput>) {
        use halcyon::widgets::tag_input::{TagEntry, TagInput, TagItem};
        let options = ["Operator 1", "Shift lead", "Maintenance"];
        let key = self.register("choice.recipients", Value::Text("Operator 1,Shift lead".into()), Rule::Text { required: false });
        let ids = move |raw: &str| {
            options
                .iter()
                .enumerate()
                .filter_map(|(i, label)| raw.split(',').any(|value| value.trim() == *label).then_some(i as u64))
                .collect::<Vec<_>>()
        };
        let selected = ids(&self.shared.lock().expect("recipients").fields[&key].raw);
        let sender = self.actions.clone();
        let control = TagInput::new()
            .with_items(
                options
                    .iter()
                    .enumerate()
                    .map(|(i, text)| TagItem {
                        id:      i as u64,
                        label:   (*text).into(),
                        group:   None,
                        enabled: true,
                    })
                    .collect(),
            )
            .with_selection(&selected)
            .on_change(move |entries| {
                let labels = entries
                    .iter()
                    .filter_map(|entry| match entry {
                        TagEntry::Item(id) => options.get(*id as usize).copied(),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                sender(Command::Text(key, labels.join(",")));
            });
        let handle = install(control);
        self.ui.projections.push(Box::new(move |tree, model| {
            let selected = ids(&model.fields[&key].raw);
            tree.update_widget(&handle, |tags, effects| {
                tags.set_selection(&selected, effects);
            })
            .expect("retained recipient chips");
        }));
    }

    pub fn stacked_text(&mut self, tree: &mut WidgetTree, parent: NodeId, caption: &str, name: &'static str, initial: &str) {
        use halcyon::core::composition::{form_field, mount, widget};
        self.text_with(name, initial, false, |input| {
            mount(tree, parent, form_field(caption, widget(input).capture()).with_flex(FlexParams::new(1.0, 1.0, 1.0))).expect("stacked field")
        });
    }

    fn register(&self, name: &'static str, initial: Value, rule: Rule) -> FieldKey {
        let key = FieldKey(name);
        self.shared.lock().expect("UI model owner").register(key, self.group, initial, rule);
        key
    }

    pub fn text(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, initial: &str, required: bool) -> WidgetHandle<TextField> {
        self.text_with(name, initial, required, |input| super::compose::put(tree, parent, input, FlexParams::fixed(26.0)))
    }

    pub fn search(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, initial: &str) -> WidgetHandle<TextField> {
        self.search_with(name, initial, |input| super::compose::put(tree, parent, input, FlexParams::fixed(26.0)))
    }

    pub(super) fn search_with(
        &mut self,
        name: &'static str,
        initial: &str,
        install: impl FnOnce(TextField) -> WidgetHandle<TextField>,
    ) -> WidgetHandle<TextField> {
        let key = self.register(name, Value::Text(initial.into()), Rule::Text { required: false });
        self.text_control_with(key, false, Some(halcyon::core::icon::IconId::SEARCH), install)
    }

    fn text_control_with(
        &mut self,
        key: FieldKey,
        numeric: bool,
        icon: Option<halcyon::core::icon::IconId>,
        install: impl FnOnce(TextField) -> WidgetHandle<TextField>,
    ) -> WidgetHandle<TextField> {
        let text = self.shared.lock().expect("UI model owner").fields[&key].raw.clone();
        let actions = self.actions.clone();
        let mut input = TextField::new().with_text(text).with_max_len(Some(16384));
        if numeric {
            input = input
                .with_text_align(TextAlign::Right)
                .with_input_mode(halcyon::core::text_edit_policy::TextInputMode::Decimal);
        }

        if let Some(icon) = icon {
            input = input.with_leading_icon(icon);
        }

        input.set_on_change(move |text| actions(Command::Text(key, text.to_owned())));
        let handle = install(input);
        let retained = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.set_text_field_text(&retained, &model.fields[&key].raw).expect("retained field");
        }));
        handle
    }

    pub fn area(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, initial: &str, height: f32) {
        self.area_with(name, initial, height, |input| super::compose::put(tree, parent, input, FlexParams::fixed(height)));
    }

    pub fn area_with(&mut self, name: &'static str, initial: &str, height: f32, install: impl FnOnce(TextArea) -> WidgetHandle<TextArea>) {
        let key = self.register(name, Value::Text(initial.into()), Rule::Text { required: false });
        let text = self.shared.lock().expect("UI model owner").fields[&key].raw.clone();
        let actions = self.actions.clone();
        let mut area = TextArea::new().with_text(text).with_fixed_height(height);
        area.set_on_change(move |text| actions(Command::Text(key, text.to_owned())));
        let handle = install(area);
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&handle, |area, effects| area.replace_text(&model.fields[&key].raw, effects))
                .expect("retained multiline field");
        }));
    }

    pub fn check(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, caption: &str, initial: bool) {
        self.check_with(name, caption, initial, |input| super::compose::put(tree, parent, input, FlexParams::default()));
    }

    pub fn check_with(
        &mut self,
        name: &'static str,
        caption: &str,
        initial: bool,
        install: impl FnOnce(Checkbox) -> WidgetHandle<Checkbox>,
    ) -> WidgetHandle<Checkbox> {
        let key = self.register(name, Value::Flag(initial), Rule::Flag);
        let value = self.shared.lock().expect("UI model owner").fields[&key].value.flag();
        let actions = self.actions.clone();
        let handle = install(
            Checkbox::checked(value)
                .with_label(caption)
                .on_toggle_changed(move |value| actions(Command::Value(key, Value::Flag(value)))),
        );
        let retained = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&retained, |widget, effects| {
                let value = model.fields[&key].value.flag();
                if widget.is_checked() != value {
                    widget.set_checked(value);
                    effects.invalidate_paint();
                }
            })
            .expect("retained checkbox");
        }));
        handle
    }

    pub fn switch(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, caption: &str, initial: bool) {
        self.switch_with(name, caption, initial, |input| super::compose::put(tree, parent, input, FlexParams::default()));
    }

    pub fn switch_with(&mut self, name: &'static str, caption: &str, initial: bool, install: impl FnOnce(Switch) -> WidgetHandle<Switch>) {
        // These switches are immediate session choices (sync, notifications and
        // unlock), rather than values in an Apply/Revert transaction.
        let key = FieldKey(name);
        self.shared
            .lock()
            .expect("UI model owner")
            .register(key, Group::Session, Value::Flag(initial), Rule::Flag);
        let value = self.shared.lock().expect("UI model owner").fields[&key].value.flag();
        let actions = self.actions.clone();
        install(
            Switch::on(value)
                .with_label(caption)
                .on_toggle_changed(move |value| actions(Command::Value(key, Value::Flag(value)))),
        );
    }

    pub fn choice(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, options: &[&str], initial: usize) -> WidgetHandle<ComboBox> {
        self.choice_with(name, options, initial, |input| super::compose::put(tree, parent, input, FlexParams::fixed(26.0)))
    }

    pub fn choice_with(
        &mut self,
        name: &'static str,
        options: &[&str],
        initial: usize,
        install: impl FnOnce(ComboBox) -> WidgetHandle<ComboBox>,
    ) -> WidgetHandle<ComboBox> {
        let key = self.register(name, Value::Choice(initial), Rule::Choice(options.len()));
        let selected = self.shared.lock().expect("UI model owner").fields[&key].value.choice();
        let mut combo = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict())).with_interaction_policy(choice_policy());
        let entries: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(index, text)| (OptionId::from_raw(index as u64), *text))
            .collect();
        combo.set_options(&entries);
        combo.set_text_input_enabled(false);
        combo
            .set_display_selection(Some(OptionId::from_raw(selected as u64)), options[selected].to_owned())
            .expect("the selected option belongs to this fixed choice");
        let actions = self.actions.clone();
        combo.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value {
                actions(Command::Value(key, Value::Choice(id.raw() as usize)));
            }
        });
        let handle = install(combo);
        let control = handle.clone();
        let options: Vec<_> = options.iter().map(|text| (*text).to_owned()).collect();
        self.ui.choices.push(Box::new(move |tree, model| {
            let selected = model.fields[&key].value.choice();
            let caption = &options[selected];
            let changed = tree
                .read_widget(&handle, |combo| combo.input_text() != caption)
                .expect("retained choice identity");
            changed.then(|| {
                (
                    handle.clone(),
                    halcyon::engines::cell_source::ComboBoxCellEditorSpec {
                        current_value: caption.clone(),
                        options:       options.iter().map(|label| (label.clone(), label.clone())).collect(),
                    },
                )
            })
        }));
        control
    }

    pub fn menu_choice(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        name: &'static str,
        rows: &[halcyon::widgets::combo_box::ChoiceMenuRow<'_>],
        initial: OptionId,
    ) -> MenuChoiceBinding {
        use halcyon::widgets::combo_box::ChoiceMenuRow;
        let offer = std::rc::Rc::new(MenuChoiceOffer {
            entries:  rows
                .iter()
                .filter_map(|row| match row {
                    ChoiceMenuRow::Item { id, label, .. } => Some((*id, (*label).to_owned())),
                    _ => None,
                })
                .collect(),
            capacity: rows.iter().filter(|row| !matches!(row, ChoiceMenuRow::Separator)).count(),
        });
        let initial = offer.ordinal(initial).expect("initial identity belongs to the offer");
        let key = self.register(name, Value::Choice(initial), Rule::Choice(offer.entries.len()));
        let ordinal = self.shared.lock().expect("menu value").fields[&key].value.choice();
        let mut combo = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict())).with_interaction_policy(choice_policy());
        combo.set_text_input_enabled(false);
        combo.set_menu_projection(rows, offer.capacity).expect("authored choice menu");
        combo
            .set_display_selection(Some(offer.id(ordinal)), offer.caption(ordinal).to_owned())
            .expect("offered initial menu value");
        let sender = self.actions.clone();
        let requested = offer.clone();
        combo.set_on_committed(move |value| {
            if let CommittedValue::ExistingOption(id) = value
                && let Some(ordinal) = requested.ordinal(*id)
            {
                sender(Command::Value(key, Value::Choice(ordinal)));
            }
        });
        let handle = super::compose::put(tree, parent, combo, FlexParams::fixed(26.0));
        let retained = handle.clone();
        let projected = offer.clone();
        self.ui.choice_selections.push(Box::new(move |tree, model| {
            let ordinal = model.fields[&key].value.choice();
            let selected = projected.id(ordinal);
            tree.read_widget(&retained, |combo| combo.selected_option() != Some(selected) || combo.input_text() != projected.caption(ordinal))
                .expect("retained menu observation")
                .then(|| (retained.clone(), selected))
        }));
        MenuChoiceBinding { control: handle, offer }
    }

    pub fn segments_with(
        &mut self,
        name: &'static str,
        options: &[&str],
        initial: usize,
        install: impl FnOnce(SegmentedControl) -> WidgetHandle<SegmentedControl>,
    ) -> WidgetHandle<SegmentedControl> {
        let key = self.register(name, Value::Choice(initial), Rule::Choice(options.len()));
        let selected = self.shared.lock().expect("UI model owner").fields[&key].value.choice();
        let actions = self.actions.clone();
        let handle = install(
            SegmentedControl::new(options.iter().map(|text| Segment::new(*text)).collect(), selected)
                .with_equal_width(true)
                .with_fill_width(true)
                .on_change(move |index| actions(Command::Value(key, Value::Choice(index)))),
        );
        let retained = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&retained, |widget, effects| {
                let value = model.fields[&key].value.choice();
                if widget.selected() != value {
                    widget.set_selected(value);
                    effects.invalidate_paint();
                }
            })
            .expect("retained segments");
        }));
        handle
    }

    pub fn slider(
        &mut self,
        tree: &mut WidgetTree,
        parent: NodeId,
        name: &'static str,
        initial: f64,
        min: f64,
        max: f64,
        decimals: usize,
    ) -> WidgetHandle<Slider> {
        let key = self.register(name, Value::Number(initial), Rule::Number { min, max, decimals });
        let slider = self.slider_control(key, min, max);
        let handle = super::compose::put(tree, parent, slider, FlexParams::new(1.0, 1.0, 26.0));
        self.observe_slider(&handle, key);
        handle
    }

    fn slider_control(&self, key: FieldKey, min: f64, max: f64) -> Slider {
        let value = self.shared.lock().expect("UI model owner").fields[&key].value.number();
        let actions = self.actions.clone();
        Slider::new(min as f32, max as f32)
            .with_value(value as f32)
            .on_value_changed(move |value| actions(Command::Value(key, Value::Number(value as f64))))
    }

    fn observe_slider(&mut self, handle: &WidgetHandle<Slider>, key: FieldKey) {
        let handle = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&handle, |widget, effects| {
                let value = model.fields[&key].value.number() as f32;
                if widget.value() != value {
                    widget.set_value(value);
                    effects.invalidate_paint();
                }
            })
            .expect("retained slider");
        }));
    }

    pub fn spin(&mut self, tree: &mut WidgetTree, parent: NodeId, name: &'static str, initial: i64, min: i64, max: i64, unit: &str) {
        let key = self.register(
            name,
            Value::Number(initial as f64),
            Rule::Number {
                min:      min as f64,
                max:      max as f64,
                decimals: 0,
            },
        );
        let value = self.shared.lock().expect("UI model owner").fields[&key].value.number() as i64;
        let actions = self.actions.clone();
        let handle = super::compose::put(
            tree,
            parent,
            SpinBox::new()
                .with_min(min)
                .with_max(max)
                .with_value(value)
                .with_unit(unit)
                .on_value_changed(move |value| actions(Command::Value(key, Value::Number(value as f64)))),
            FlexParams::fixed(26.0),
        );
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&handle, |widget, effects| {
                let value = model.fields[&key].value.number() as i64;
                if widget.value() != value {
                    widget.set_value(value);
                    effects.invalidate_paint();
                }
            })
            .expect("retained spin");
        }));
    }

    pub fn feedback_with(&mut self, name: &'static str, hint: &str, install: impl FnOnce(Label) -> WidgetHandle<Label>) {
        let key = FieldKey(name);
        let hint = hint.to_owned();
        let handle = install(Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary));
        self.ui
            .dynamic(handle, move |model| model.fields[&key].error.clone().unwrap_or_else(|| hint.clone()));
    }
}
