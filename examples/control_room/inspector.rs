//! Retained ordinary editors bind to a qualified sample subject, never a row slot.

use super::{
    commands::{Actions, Command},
    data::InspectorSource,
    layout::{Fit, GridBuilder, Surface},
    model::{InspectorProperty as Property, MODES, PointField, PointId, Setting, Shared, Value},
    ui::{self, Ui, rect},
};
use halcyon::{
    core::{
        composition::{mount, property_editor, scroll_area, widget},
        layout::{Alignment, Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        default_selection_resolver::DefaultSelectionResolver,
        selection_resolver::{CommittedValue, OptionId, ResolverHandle},
    },
    utils::id::WidgetInternalId,
    widgets::{checkbox::Checkbox, combo_box::ComboBox, flex::Flex, property_editor::PropertyEditor, slider::Slider},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Row {
    section: &'static str,
    caption: &'static str,
    height:  f32,
    heading: bool,
    toggle:  Option<super::model::FieldKey>,
    measure: Option<halcyon::widgets::label::Label>,
}

struct Rows {
    id:            WidgetInternalId,
    rows:          Vec<Row>,
    visible:       Rc<RefCell<Vec<bool>>>,
    caption_width: Rc<Cell<f32>>,
    size:          Size,
}

impl WidgetDowncast for Rows {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Rows {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        assert_eq!(children.len(), self.rows.len());
        // All retained property captions participate, including folded/filtered
        // rows, so a view change cannot shift the shared editor axis.
        let caption_width = self
            .rows
            .iter_mut()
            .filter_map(|row| row.measure.as_mut())
            .map(|label| label.layout(cx, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &[]).size.width)
            .fold(0.0_f32, f32::max);
        self.caption_width.set(caption_width);
        let width = constraints.max_width.max(24.0 + caption_width + 10.0 + 158.0);
        let mut y = 0.0;
        let visible = self.visible.borrow();
        for ((&child, row), visible) in children.iter().zip(&self.rows).zip(visible.iter()) {
            if !visible || constraints.max_width <= 0.0 || constraints.max_height <= 0.0 {
                cx.layout_child(child, Constraints::tight(Size::zero()));
                cx.set_child_rect(child, RectF::new(0.0, 0.0, 0.0, 0.0));
                continue;
            }

            let height = if row.height == 0.0 {
                cx.layout_child(child, Constraints::new(width, width, 0.0, f32::INFINITY)).height
            } else if row.heading {
                row.height
            } else {
                row.height.max(cx.theme.geometry.text_field.height + 4.0)
            };
            cx.layout_child(child, Constraints::tight(Size::new(width, height)));
            cx.set_child_rect(child, rect(0.0, y, width, height));
            y += height;
        }

        self.size = if y > 0.0 { Size::new(width, y) } else { Size::zero() };
        LayoutResult::new(constraints.constrain(self.size), self.size)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn clip_bounds(&self) -> Option<RectF> {
        Some(RectF::new(0.0, 0.0, self.size.width, self.size.height))
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomInspectorRows"
    }
}

struct Bindings<'a> {
    subject: Rc<Cell<Option<PointId>>>,
    shared:  &'a Shared,
    actions: &'a Actions,
    ui:      &'a mut Ui,
}

impl Bindings<'_> {
    fn number(&mut self, row: &mut GridBuilder<'_>, bounds: RectF, property: Property) {
        super::numeric::mount(row, bounds, self.shared, self.actions, self.ui, super::numeric::Subject::Inspector(self.subject.clone()), property, false);
    }

    fn choice(&mut self, row: &mut GridBuilder<'_>, bounds: RectF, property: Property, options: &'static [&'static str]) {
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
        let handle = row.add(bounds, Fit::Control, combo);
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

    fn check(&mut self, row: &mut GridBuilder<'_>, bounds: RectF, setting: Setting, caption: &str) {
        let sender = self.actions.clone();
        let subject = self.subject.clone();
        let handle = row.add(
            bounds,
            Fit::Control,
            Checkbox::checked(false).with_label(caption).on_toggle_changed(move |value| {
                if let Some(id) = subject.get() {
                    sender(Command::InspectorValue(id, Property::Setting(setting), Value::Flag(value)));
                }
            }),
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

pub(super) fn mount_body(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let subject = Rc::new(Cell::new(shared.lock().expect("inspector subject").selected_point));
    let current_subject = subject.clone();
    ui.projections.push(Box::new(move |_, model| current_subject.set(model.selected_point)));
    let mut properties = super::sheets::pane(grid, rect(0.0, 138.0, 380.0, 838.0), Surface::None);
    let parent = properties.reserve(rect(0.0, 0.0, 380.0, 838.0), Fit::Fill);
    let body = mount(
        properties.tree,
        parent,
        scroll_area(widget(Flex::column().with_align_items(Alignment::Stretch)).capture())
            .with_horizontal_scrollbar(true)
            .with_flex(halcyon::core::layout::FlexParams::flexible(1.0)),
    )
    .expect("inspector scroll content");
    let body = properties.tree.resolve_widget(&body).expect("inspector content identity");
    let visible = Rc::new(RefCell::new(Vec::new()));
    let caption_width = Rc::new(Cell::new(0.0));
    let rows = mount(
        properties.tree,
        body,
        widget(Rows {
            id:            WidgetInternalId::new(),
            rows:          Vec::new(),
            visible:       visible.clone(),
            caption_width: caption_width.clone(),
            size:          Size::zero(),
        })
        .capture(),
    )
    .expect("inspector property rows");
    let root = properties.tree.resolve_widget(&rows).expect("inspector row identity");
    let mut specs = Vec::new();
    let mut binding = Bindings { subject, shared, actions, ui };
    let sections: &[(&str, &str, &[&str])] = &[
        ("General", "inspector.general", &["Tag", "Type", "I/O address", "Area"]),
        ("Control", "inspector.control", &["Mode", "Setpoint", "Master", "Output"]),
        ("Limits", "inspector.limits", &["High", "Low", "On delay", "Off delay"]),
        ("Scaling", "inspector.scaling", &["Raw", "Scaled", "Damping", "Low-flow cut-off"]),
        ("Tuning", "inspector.tuning", &["P / I / D"]),
        ("Totaliser", "inspector.totaliser", &["Enabled", "Unit"]),
    ];
    for &(section, key, captions) in sections {
        let slot = row_slot(properties.tree, root, visible.clone(), specs.len());
        super::fold::bind(properties.tree, slot, key, section, super::model::Group::Session, true, false, shared, actions, binding.ui);
        specs.push(Row {
            section,
            caption: section,
            height: 24.0,
            heading: true,
            toggle: Some(super::model::FieldKey(key)),
            measure: None,
        });
        for &caption in captions {
            let height = if section == "General" || section == "Totaliser" { 28.0 } else { 34.0 };
            let slot = row_slot(properties.tree, root, visible.clone(), specs.len());
            let mut row = GridBuilder::new(properties.tree, slot, 380.0, height, Surface::None);
            row.shared_caption_columns(&[(rect(12.0, 0.0, 356.0, height), 142.0)], caption_width.clone());
            ui::caption(&mut row, rect(12.0, 0.0, 118.0, height), caption);
            let value_rect = rect(142.0, 0.0, 226.0, height);
            match (section, caption) {
                ("General", _) => {
                    let label = ui::label(&mut row, value_rect, "");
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

                ("Control", "Mode") => binding.choice(&mut row, value_rect, Property::Point(PointField::Mode), &MODES),
                ("Control", "Setpoint") => binding.number(&mut row, rect(142.0, 0.0, 174.0, height), Property::Point(PointField::Setpoint)),
                ("Control", "Master") => binding.choice(&mut row, value_rect, Property::Setting(Setting::Master), &["Remote", "Local"]),
                ("Control", "Output") => {
                    let sender = actions.clone();
                    let current = binding.subject.clone();
                    let slider = Slider::new(0.0, 100.0).on_value_changed(move |number| {
                        if let Some(id) = current.get() {
                            sender(Command::InspectorValue(id, Property::Setting(Setting::Output), Value::Number(number as f64)));
                        }
                    });
                    let (_, slider) = super::numeric::mount_with(
                        &mut row,
                        shared,
                        actions,
                        binding.ui,
                        super::numeric::Subject::Inspector(binding.subject.clone()),
                        Property::Setting(Setting::Output),
                        false,
                        move |row, field| {
                            let field = field
                                .with_affixes(halcyon::widgets::text_field::TextAffixes::new("", "%").expect("output unit"))
                                .expect("valid output affix");
                            let (slider, input) = ui::slider_number_row(row, value_rect, 78.0, slider, field);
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

                ("Limits", "High" | "Low") => binding.number(
                    &mut row,
                    rect(142.0, 0.0, 174.0, height),
                    Property::Point(if caption == "High" { PointField::High } else { PointField::Low }),
                ),
                ("Limits", "On delay" | "Off delay") => {
                    binding.number(
                        &mut row,
                        rect(142.0, 0.0, 174.0, height),
                        Property::Setting(if caption == "On delay" { Setting::OnDelay } else { Setting::OffDelay }),
                    );
                    ui::muted(&mut row, rect(326.0, 0.0, 42.0, height), "s");
                }

                ("Scaling", "Raw" | "Scaled") => {
                    let (low, high, unit) = if caption == "Raw" {
                        (Setting::RawLow, Setting::RawHigh, "mA")
                    } else {
                        (Setting::ScaledLow, Setting::ScaledHigh, "")
                    };
                    binding.number(&mut row, rect(142.0, 0.0, 78.0, height), Property::Setting(low));
                    ui::muted(&mut row, rect(224.0, 0.0, 22.0, height), "…");
                    binding.number(&mut row, rect(250.0, 0.0, 78.0, height), Property::Setting(high));
                    ui::muted(&mut row, rect(336.0, 0.0, 32.0, height), unit);
                }

                ("Scaling", "Low-flow cut-off") => binding.check(&mut row, value_rect, Setting::Cutoff, ""),
                ("Scaling", "Damping") => {
                    binding.number(&mut row, rect(142.0, 0.0, 174.0, height), Property::Setting(Setting::Damping));
                    ui::muted(&mut row, rect(326.0, 0.0, 42.0, height), "s");
                }

                ("Tuning", _) => {
                    for (index, setting) in [Setting::P, Setting::I, Setting::D].into_iter().enumerate() {
                        binding.number(&mut row, rect(142.0 + index as f32 * 233.0 / 3.0, 0.0, 212.0 / 3.0, height), Property::Setting(setting));
                    }
                }

                ("Totaliser", "Enabled") => binding.check(&mut row, value_rect, Setting::Totaliser, ""),
                ("Totaliser", "Unit") => binding.choice(&mut row, value_rect, Property::Setting(Setting::Unit), &["m³", "L", "kg"]),
                _ => unreachable!("declared inspector row"),
            }

            if matches!((section, caption), ("Control", "Setpoint") | ("Limits", "High" | "Low")) {
                let unit = ui::muted(&mut row, rect(326.0, 0.0, 42.0, height), "");
                binding.ui.dynamic(unit, |model| {
                    model
                        .selected_point
                        .and_then(|id| model.point(id))
                        .map_or(String::new(), |point| point.unit.into())
                });
            }

            row.finish();
            specs.push(Row {
                section,
                caption,
                height,
                heading: false,
                toggle: Some(super::model::FieldKey(key)),
                measure: Some(halcyon::widgets::label::Label::new(caption).with_size(ui::CAPTION_SIZE)),
            });
        }
    }

    for (key, title) in [("inspector.calibration", "Calibration"), ("inspector.maintenance", "Maintenance")] {
        let slot = row_slot(properties.tree, root, visible.clone(), specs.len());
        let parent = mount(properties.tree, slot, widget(Flex::column()).capture()).expect("inspector disclosure row");
        let parent = properties.tree.resolve_widget(&parent).expect("inspector disclosure identity");
        let content = super::fold::bind(properties.tree, parent, key, title, super::model::Group::Session, false, true, shared, actions, binding.ui)
            .expect("inspector section content");
        let mut body = GridBuilder::new(properties.tree, content, 380.0, 28.0, Surface::None);
        ui::muted(
            &mut body,
            rect(12.0, 0.0, 356.0, 28.0),
            if title == "Calibration" {
                "Last checked 2026-10-12 · sample record"
            } else {
                "Next review 2027-04 · sample record"
            },
        );
        body.finish();
        specs.push(Row {
            section: title,
            caption: title,
            height:  0.0,
            heading: true,
            toggle:  None,
            measure: None,
        });
    }

    properties
        .tree
        .update_widget(&rows, |rows, effects| {
            *rows.visible.borrow_mut() = vec![true; specs.len()];
            rows.rows = specs;
            effects.invalidate_layout();
        })
        .expect("inspector layout qualification");
    binding.ui.projections.push(Box::new(move |tree, model| {
        let tab = model.fields[&super::model::FieldKey("inspector.tab")].value.choice();
        let filter = model.fields[&super::model::FieldKey("inspector.filter")].raw.to_lowercase();
        tree.update_widget(&rows, |rows, effects| {
            let next: Vec<_> = rows
                .rows
                .iter()
                .map(|row| {
                    model.selected_point.is_some()
                        && (row.heading || !filter.is_empty() || row.toggle.is_none_or(|key| model.fields[&key].value.flag()))
                        && (tab == 0 || tab == 1 && row.section == "Limits")
                        && (filter.is_empty()
                            || row.section.to_lowercase().contains(&filter)
                            || row.caption.to_lowercase().contains(&filter)
                            || row.heading
                                && rows
                                    .rows
                                    .iter()
                                    .any(|child| child.section == row.section && child.caption.to_lowercase().contains(&filter)))
                })
                .collect();
            if next != *rows.visible.borrow() {
                *rows.visible.borrow_mut() = next;
                effects.invalidate_layout();
            }
        })
        .expect("actual property filter");
    }));
    let properties = properties.finish();
    let mut history = super::sheets::pane(grid, rect(0.0, 138.0, 380.0, 838.0), Surface::None);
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
    let parent = history.reserve(rect(0.0, 0.0, 380.0, 838.0), Fit::Fill);
    let editor = mount(history.tree, parent, property_editor(editor).capture()).expect("actual inspector history");
    let history = history.finish();
    let source = shared.clone();
    let mut previous = None;
    binding.ui.projections.push(Box::new(move |tree, model| {
        let tab = model.fields[&super::model::FieldKey("inspector.tab")].value.choice();
        for (handle, visible) in [(&properties, tab != 2), (&history, tab == 2)] {
            tree.update_widget(handle, |grid, effects| {
                if grid.visible != visible {
                    grid.visible = visible;
                    effects.invalidate_layout();
                }
            })
            .expect("inspector tab content");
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

fn row_slot(tree: &mut halcyon::core::widget_tree::WidgetTree, parent: NodeId, visible: Rc<RefCell<Vec<bool>>>, index: usize) -> NodeId {
    let slot = mount(
        tree,
        parent,
        widget(halcyon::widgets::retained_slot::RetainedSlot::new().with_visibility(move || visible.borrow().get(index).copied().unwrap_or(true))).capture(),
    )
    .expect("retained Inspector row visibility");
    tree.resolve_widget(&slot).expect("Inspector row slot")
}
