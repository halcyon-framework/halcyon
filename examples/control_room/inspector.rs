//! Retained ordinary editors bind to a qualified sample subject, never a row slot.

use super::{
    commands::{Actions, Command},
    data::InspectorSource,
    model::{InspectorProperty as Property, MODES, PointField, PointId, Setting, Shared, Value},
    ui::{self, Ui},
};
use halcyon::{
    core::{
        composition::{form_row, mount, property_editor, scroll_area, widget},
        layout::{Alignment, FlexParams},
        widget_tree::{NodeId, WidgetHandle, WidgetTree},
    },
    model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{CommittedValue, OptionId, ResolverHandle},
    },
    widgets::{
        checkbox::Checkbox,
        combo_box::ComboBox,
        control_alignment_group::ControlAlignmentGroup,
        flex::Flex,
        form_row::{FormCaptionReserve, FormCaptionStyle, FormRow},
        label::Label,
        property_editor::PropertyEditor,
        retained_slot::RetainedSlot,
        slider::Slider,
    },
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Row {
    section: &'static str,
    caption: &'static str,
    heading: bool,
    toggle:  Option<super::model::FieldKey>,
}

struct Bindings<'a> {
    subject: Rc<Cell<Option<PointId>>>,
    shared:  &'a Shared,
    actions: &'a Actions,
    ui:      &'a mut Ui,
}

impl Bindings<'_> {
    fn number(&mut self, tree: &mut WidgetTree, parent: NodeId, property: Property) {
        super::numeric::mount(tree, parent, self.shared, self.actions, self.ui, super::numeric::Subject::Inspector(self.subject.clone()), property, false);
    }

    fn choice(&mut self, tree: &mut WidgetTree, parent: NodeId, property: Property, options: &'static [&'static str]) {
        let mut combo = ComboBox::new(ResolverHandle::new(DefaultSelectionResolver::strict())).with_interaction_policy(ui::choice_policy());
        combo.set_options(
            &options
                .iter()
                .enumerate()
                .map(|(i, label)| (OptionId::from_raw(i as u64), *label))
                .collect::<Vec<_>>(),
        );
        combo.set_text_input_enabled(false);
        let model = self.shared.lock().expect("initial inspector choice");
        let initial = self.subject.get().and_then(|id| {
            model.point(id).map(|point| match property {
                Property::Point(PointField::Mode) => MODES.iter().position(|mode| *mode == point.mode()).expect("admitted mode"),
                Property::Setting(setting) => model.inspector.value(id, setting).choice(),
                _ => unreachable!("declared choice"),
            })
        });
        if let Some(index) = initial {
            combo
                .set_display_selection(Some(OptionId::from_raw(index as u64)), options[index].into())
                .expect("initial property choice");
        }

        drop(model);
        let sender = self.actions.clone();
        let subject = self.subject.clone();
        combo.set_on_committed(move |value| {
            if let (Some(id), CommittedValue::ExistingOption(option)) = (subject.get(), value) {
                sender(Command::InspectorValue(id, property, Value::Choice(option.raw() as usize)));
            }
        });
        let handle = ui::put_control(tree, parent, combo, FlexParams::new(1.0, 1.0, 26.0));
        let availability = handle.clone();
        self.ui.projections.push(Box::new(move |tree, model| {
            tree.request_widget_enabled_handle(&availability, model.selected_point.is_some())
                .expect("point choice availability");
        }));
        self.ui.choices.push(Box::new(move |tree, model| {
            let index = model.selected_point.and_then(|id| {
                model.point(id).map(|point| match property {
                    Property::Point(PointField::Mode) => MODES.iter().position(|mode| *mode == point.mode()).expect("admitted mode"),
                    Property::Setting(setting) => model.inspector.value(id, setting).choice(),
                    _ => unreachable!("declared choice"),
                })
            });
            let caption = index.map(|i| options[i]).unwrap_or_default();
            let changed = tree
                .read_widget(&handle, |combo| combo.input_text() != caption)
                .expect("retained point choice identity");
            changed.then(|| {
                (
                    handle.clone(),
                    halcyon::engines::cell_source::ComboBoxCellEditorSpec {
                        current_value: caption.into(),
                        options:       options.iter().map(|label| ((*label).into(), (*label).into())).collect(),
                    },
                )
            })
        }));
    }

    fn check(&mut self, tree: &mut WidgetTree, parent: NodeId, setting: Setting, caption: &str) {
        let sender = self.actions.clone();
        let subject = self.subject.clone();
        let handle = ui::put_control(
            tree,
            parent,
            Checkbox::checked(false).with_label(caption).on_toggle_changed(move |value| {
                if let Some(id) = subject.get() {
                    sender(Command::InspectorValue(id, Property::Setting(setting), Value::Flag(value)));
                }
            }),
            FlexParams::new(1.0, 1.0, 26.0),
        );
        self.ui.projections.push(Box::new(move |tree, model| {
            let value = model.selected_point.map(|id| model.inspector.value(id, setting).flag());
            tree.update_widget(&handle, |check, effects| {
                if check.is_checked() != value.unwrap_or(false) {
                    check.set_checked(value.unwrap_or(false));
                    effects.invalidate_paint();
                }

                check.set_disabled(value.is_none());
            })
            .expect("retained totaliser choice");
        }));
    }
}

pub(super) fn mount_body(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let subject = Rc::new(Cell::new(shared.lock().expect("inspector subject").selected_point));
    let current_subject = subject.clone();
    ui.projections.push(Box::new(move |_, model| current_subject.set(model.selected_point)));
    let active = Rc::new(Cell::new(0));
    let switcher = super::compose::put(tree, parent, halcyon::widgets::tab_switcher::TabSwitcher::new(active.clone()), FlexParams::new(1.0, 1.0, 1.0));
    let root = tree.resolve_widget(&switcher).expect("inspector branch owner");
    let mut page_slots = Vec::new();
    for index in 0..2 {
        let read = active.clone();
        page_slots.push(super::compose::put(tree, root, RetainedSlot::new().with_visibility(move || read.get() == index), FlexParams::default()));
    }
    let properties = tree.resolve_widget(&page_slots[0]).expect("properties page");
    let parent = properties;
    let body = mount(
        tree,
        parent,
        scroll_area(widget(Flex::column().with_align_items(Alignment::Stretch)).capture())
            .with_horizontal_scrollbar(true)
            .with_flex(halcyon::core::layout::FlexParams::flexible(1.0)),
    )
    .expect("inspector scroll content");
    let body = tree.resolve_widget(&body).expect("inspector content identity");
    let visible = Rc::new(RefCell::new(Vec::new()));
    let sections: &[(&str, &str, &[&str])] = &[
        ("General", "inspector.general", &["Tag", "Type", "I/O address", "Area"]),
        ("Control", "inspector.control", &["Mode", "Setpoint", "Master", "Output"]),
        ("Limits", "inspector.limits", &["High", "Low", "On delay", "Off delay"]),
        ("Scaling", "inspector.scaling", &["Raw", "Scaled", "Damping", "Low-flow cut-off"]),
        ("Tuning", "inspector.tuning", &["P / I / D"]),
        ("Totaliser", "inspector.totaliser", &["Enabled", "Unit"]),
    ];
    let captions: Vec<_> = sections.iter().flat_map(|(_, _, captions)| captions.iter().copied()).collect();
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(captions.iter().copied(), style.clone())
        .expect("Inspector caption reserve")
        .with_spacing(12.0, 10.0)
        .expect("Inspector caption spacing");
    let stack = mount(tree, body, widget(ControlAlignmentGroup::column().with_full_width_rows(true)).capture()).expect("Inspector outer row stack");
    let root = tree.resolve_widget(&stack).expect("Inspector outer row stack identity");
    let mut specs = Vec::new();
    let mut slots = Vec::new();
    let mut binding = Bindings { subject, shared, actions, ui };
    for &(section, key, captions) in sections {
        let slot = row_slot(tree, root, visible.clone(), specs.len(), false, &mut slots);
        super::fold::bind(tree, slot, key, section, super::model::Group::Session, true, false, shared, actions, binding.ui);
        specs.push(Row {
            section,
            caption: section,
            heading: true,
            toggle: Some(super::model::FieldKey(key)),
        });

        let body = section_body(tree, root, visible.clone(), specs.len()..specs.len() + captions.len());
        let rows = ui::FormRows::reserved(tree, body, reserve.clone(), style.clone(), 12.0).root;

        for &caption in captions {
            let slot = row_slot(tree, rows, visible.clone(), specs.len(), true, &mut slots);
            let height = if section == "General" { 28.0 } else { 34.0 };
            let row = mount(
                tree,
                slot,
                form_row(ui::form_caption(caption), widget(Flex::row().with_spacing(6.0).with_align_items(Alignment::Center)).capture()).with_layout(
                    FormRow::new()
                        .with_body_minimum(158.0)
                        .expect("inspector body minimum")
                        // Editor rows use FormRow's stock theme-derived body height.
                        .with_minimum_height(if section == "General" { height } else { 0.0 })
                        .expect("inspector row height")
                        .with_vertical_padding((height - 26.0) * 0.5)
                        .expect("inspector row padding"),
                ),
            )
            .expect("ordinary inspector form row");
            let parent = tree.resolve_widget(&row).expect("inspector body");
            match (section, caption) {
                ("General", _) => {
                    let label = ui::put_control(tree, parent, Label::new(""), FlexParams::new(1.0, 1.0, 26.0));
                    binding.ui.dynamic(label, move |model| {
                        model
                            .selected_point
                            .and_then(|id| model.point(id))
                            .map(|point| match caption {
                                "Tag" => point.tag.clone(),
                                "Type" => {
                                    if point.id == PointId(6) {
                                        "Flow controller".into()
                                    } else {
                                        "Analogue input".into()
                                    }
                                }
                                "I/O address" => format!("AI-{:02}.{:02}", (point.id.0 - 1) / 8 + 1, (point.id.0 - 1) % 8 + 1),
                                _ => "Unit 200 · Train A".into(),
                            })
                            .unwrap_or_default()
                    });
                }
                ("Control", "Mode") => binding.choice(tree, parent, Property::Point(PointField::Mode), &MODES),
                ("Control", "Setpoint") => binding.number(tree, parent, Property::Point(PointField::Setpoint)),
                ("Control", "Master") => binding.choice(tree, parent, Property::Setting(Setting::Master), &["Remote", "Local"]),
                ("Control", "Output") => {
                    let sender = actions.clone();
                    let current = binding.subject.clone();
                    let slider = Slider::new(0.0, 100.0).on_value_changed(move |number| {
                        if let Some(id) = current.get() {
                            sender(Command::InspectorValue(id, Property::Setting(Setting::Output), Value::Number(number as f64)));
                        }
                    });
                    let (_, slider) = super::numeric::mount_with(
                        tree,
                        parent,
                        shared,
                        actions,
                        binding.ui,
                        super::numeric::Subject::Inspector(binding.subject.clone()),
                        Property::Setting(Setting::Output),
                        false,
                        move |tree, parent, field| {
                            let (slider, input) = mount(tree, parent, ui::slider_number_content(slider, field, 78.0)).expect("inspector Output composition");
                            (input, slider)
                        },
                    );
                    binding.ui.projections.push(Box::new(move |tree, model| {
                        let number = model
                            .selected_point
                            .map(|id| model.inspector.value(id, Setting::Output).number())
                            .unwrap_or(0.0) as f32;
                        tree.update_widget(&slider, |slider, effects| {
                            if slider.value() != number {
                                slider.set_value(number);
                                effects.invalidate_paint();
                            }
                        })
                        .expect("selected point output slider");
                    }));
                }
                ("Limits", "High" | "Low") => binding.number(tree, parent, Property::Point(if caption == "High" { PointField::High } else { PointField::Low })),
                ("Limits", "On delay" | "Off delay") => {
                    binding.number(tree, parent, Property::Setting(if caption == "On delay" { Setting::OnDelay } else { Setting::OffDelay }))
                }
                ("Scaling", "Raw" | "Scaled") => {
                    let (low, high) = if caption == "Raw" {
                        (Setting::RawLow, Setting::RawHigh)
                    } else {
                        (Setting::ScaledLow, Setting::ScaledHigh)
                    };
                    binding.number(tree, parent, Property::Setting(low));
                    ui::put_control(tree, parent, Label::new("…").with_color_role(halcyon::widgets::label::LabelColorRole::Secondary), FlexParams::default());
                    binding.number(tree, parent, Property::Setting(high));
                }
                ("Scaling", "Low-flow cut-off") => binding.check(tree, parent, Setting::Cutoff, ""),
                ("Scaling", "Damping") => binding.number(tree, parent, Property::Setting(Setting::Damping)),
                ("Tuning", _) => {
                    for setting in [Setting::P, Setting::I, Setting::D] {
                        binding.number(tree, parent, Property::Setting(setting));
                    }
                }
                ("Totaliser", "Enabled") => binding.check(tree, parent, Setting::Totaliser, ""),
                ("Totaliser", "Unit") => binding.choice(tree, parent, Property::Setting(Setting::Unit), &["m³", "L", "kg"]),
                _ => unreachable!("declared inspector row"),
            }
            specs.push(Row {
                section,
                caption,
                heading: false,
                toggle: Some(super::model::FieldKey(key)),
            });
        }
    }

    for (key, title) in [("inspector.calibration", "Calibration"), ("inspector.maintenance", "Maintenance")] {
        let slot = row_slot(tree, root, visible.clone(), specs.len(), false, &mut slots);
        let parent = mount(tree, slot, widget(Flex::column().with_align_items(Alignment::Stretch)).capture()).expect("inspector disclosure row");
        let parent = tree.resolve_widget(&parent).expect("inspector disclosure identity");
        let content = super::fold::bind(tree, parent, key, title, super::model::Group::Session, false, true, shared, actions, binding.ui)
            .expect("inspector section content");
        let content = padded_body(tree, content);
        mount(
            tree,
            content,
            form_row(
                ui::form_caption(""),
                widget(
                    Label::new(if title == "Calibration" {
                        "Last checked 2026-10-12 · sample record"
                    } else {
                        "Next review 2027-04 · sample record"
                    })
                    .with_size(12.0)
                    .with_color_role(halcyon::widgets::label::LabelColorRole::Secondary),
                ),
            )
            .with_layout(
                FormRow::new()
                    .with_spacing(12.0, 0.0)
                    .expect("disclosure inset")
                    .with_minimum_height(28.0)
                    .expect("disclosure row"),
            ),
        )
        .expect("ordinary disclosure content");
        specs.push(Row {
            section: title,
            caption: title,
            heading: true,
            toggle:  None,
        });
    }

    *visible.borrow_mut() = vec![true; specs.len()];
    let toggle_keys = sections.iter().map(|(_, key, _)| super::model::FieldKey(key)).collect::<Vec<_>>();
    let mut previous_visibility = None;
    binding.ui.projections.push(Box::new(move |tree, model| {
        let tab = model.fields[&super::model::FieldKey("inspector.tab")].value.choice();
        let raw_filter = &model.fields[&super::model::FieldKey("inspector.filter")].raw;
        let expanded: [bool; 6] = std::array::from_fn(|index| model.fields[&toggle_keys[index]].value.flag());
        let present = model.selected_point.is_some();
        if previous_visibility.as_ref().is_some_and(|(old_present, old_tab, old_expanded, old_filter)| {
            *old_present == present && *old_tab == tab && *old_expanded == expanded && old_filter == raw_filter
        }) {
            return;
        }
        previous_visibility = Some((present, tab, expanded, raw_filter.clone()));
        let filter = raw_filter.to_lowercase();
        let next: Vec<_> = specs
            .iter()
            .map(|row| {
                model.selected_point.is_some()
                    && (row.heading || !filter.is_empty() || row.toggle.is_none_or(|key| model.fields[&key].value.flag()))
                    && (tab == 0 || tab == 1 && row.section == "Limits")
                    && (filter.is_empty()
                        || row.section.to_lowercase().contains(&filter)
                        || row.caption.to_lowercase().contains(&filter)
                        || row.heading
                            && specs
                                .iter()
                                .any(|child| child.section == row.section && child.caption.to_lowercase().contains(&filter)))
            })
            .collect();
        let changed: Vec<_> = visible
            .borrow()
            .iter()
            .zip(&next)
            .enumerate()
            .filter_map(|(index, (old, new))| (old != new).then_some(index))
            .collect();
        if !changed.is_empty() {
            *visible.borrow_mut() = next;
            for index in changed {
                tree.update_widget(&slots[index], |_, effects| effects.invalidate_layout())
                    .expect("inspector slot membership");
            }
        }
    }));
    let history = tree.resolve_widget(&page_slots[1]).expect("history page");
    let mut editor = PropertyEditor::new();
    editor.add_name_column("Source");
    let column = editor.add_value_column("Event");
    editor.set_column_elastic(column);
    editor.set_footer_height(0.0);
    editor.set_data_source(Rc::new(RefCell::new(InspectorSource {
        model:        shared.clone(),
        subject:      None,
        value_column: Some(column),
        tab:          2,
        filter:       String::new(),
    })));
    let parent = history;
    let editor = mount(tree, parent, property_editor(editor).capture()).expect("actual inspector history");
    let source = shared.clone();
    let mut previous = None;
    binding.ui.projections.push(Box::new(move |tree, model| {
        let tab = model.fields[&super::model::FieldKey("inspector.tab")].value.choice();
        let next_page = usize::from(tab == 2);
        if active.replace(next_page) != next_page {
            for slot in &page_slots {
                tree.update_widget(slot, |_, effects| effects.invalidate_layout())
                    .expect("inspector page visibility");
            }
            tree.update_widget(&switcher, |_, effects| effects.invalidate_layout())
                .expect("inspector page settlement");
        }

        let next = (
            model.selected_point,
            model.fields[&super::model::FieldKey("inspector.filter")].raw.to_lowercase(),
            model.events.front().map_or(0, |event| event.id),
        );
        if previous.as_ref() != Some(&next) {
            let data = Rc::new(RefCell::new(InspectorSource {
                model:        source.clone(),
                subject:      next.0,
                value_column: Some(column),
                tab:          2,
                filter:       next.1.clone(),
            }));
            tree.update_widget(&editor, |editor, effects| {
                editor.set_data_source(data);
                effects.invalidate_layout();
            })
            .expect("selected point history");
            previous = Some(next);
        }
    }));
}

fn padded_body(tree: &mut WidgetTree, parent: NodeId) -> NodeId {
    super::compose::padded(
        tree,
        parent,
        FlexParams::default(),
        halcyon::core::layout::EdgeInsets {
            left:   0.0,
            right:  0.0,
            top:    6.0,
            bottom: 6.0,
        },
        0.0,
    )
}

fn section_body(tree: &mut WidgetTree, parent: NodeId, visible: Rc<RefCell<Vec<bool>>>, rows: std::ops::Range<usize>) -> NodeId {
    let slot = mount(
        tree,
        parent,
        widget(RetainedSlot::new().with_visibility(move || rows.clone().any(|index| visible.borrow().get(index).copied().unwrap_or(true)))).capture(),
    )
    .expect("retained Inspector section body");
    let parent = tree.resolve_widget(&slot).expect("Inspector section body identity");

    padded_body(tree, parent)
}

fn row_slot(
    tree: &mut WidgetTree,
    parent: NodeId,
    visible: Rc<RefCell<Vec<bool>>>,
    index: usize,
    aligned: bool,
    slots: &mut Vec<WidgetHandle<RetainedSlot>>,
) -> NodeId {
    let slot = mount(tree, parent, widget(RetainedSlot::new().with_visibility(move || visible.borrow().get(index).copied().unwrap_or(true))).capture())
        .expect("retained Inspector row visibility");
    let node = tree.resolve_widget(&slot).expect("Inspector row slot");
    tree.set_control_alignment_member(node, aligned);
    slots.push(slot);
    node
}
