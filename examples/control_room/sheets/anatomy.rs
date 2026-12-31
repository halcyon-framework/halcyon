//! Live controls beside explicit, noninteractive comparative state specimens.

mod cells;

use super::{
    super::{
        commands::{Actions, Command, DialogKind, click},
        layout::{Fit, GridBuilder, Surface},
        model::{FieldKey, Group, Shared, Value},
        specimens::Kind,
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::{
    core::{
        appearance::{ButtonTone, ProductAppearanceOwner, ProductSelectionFact, ToolbarButtonTone},
        composition::{mount as install, widget},
        icon::IconId,
        layout::FlexParams,
    },
    model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem},
    widgets::{
        button::Button,
        checkbox::{AggregateCheckbox, AggregateSummary},
        control_preview::PreviewState,
        dropdown_menu::DropdownMenu,
        flex::Flex,
        label::Label,
        progress_bar::ProgressBar,
    },
};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    controls(grid, shared, actions, ui);
    cells::mount(grid, shared, actions, ui);
    variants(grid, shared, actions, ui);
    menus(grid, shared, actions, ui);
    signals(grid, actions);
    super::workbench::mount(grid, shared, actions, ui);
    grid.seam(1100.0, 0.0, 1.0, 1016.0);
    grid.seam(0.0, 712.0, 1100.0, 1.0);
}

fn controls(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut frame = pane(grid, rect(0.0, 0.0, 1100.0, 712.0), Surface::Pane);
    ui::header(&mut frame, 0.0, 1100.0, "Controls and states", "Each row shows one control across five states");
    let mut pane = frame.scrolling(rect(0.0, 30.0, 1100.0, 682.0), 1100.0, Surface::Pane).with_offset(0.0, -30.0);
    for (index, caption) in ["NORMAL", "HOVER", "FOCUS", "PRESSED / ACTIVE", "DISABLED"].iter().enumerate() {
        ui::muted(&mut pane, rect(166.0 + index as f32 * 183.5, 31.0, 170.0, 26.0), *caption);
    }

    let rows = [
        (Kind::Button, "Button", "Acknowledge"),
        (Kind::Primary, "Primary button", "Execute"),
        (Kind::Destructive, "Destructive button", "Trip pump"),
        (Kind::Icons, "Icon button", ""),
        (Kind::Text, "Text field", "PT-2041"),
        (Kind::Number, "Numeric spinner", "1450"),
        (Kind::Dropdown, "Dropdown", "Cascade"),
        (Kind::Search, "Search", "valve"),
        (Kind::Slider, "Slider", "62%"),
        (Kind::Segments, "Segmented", "Auto / Man / Off"),
        (Kind::Check, "Checkbox", "Interlock"),
        (Kind::Radio, "Radio", "Remote"),
        (Kind::Switch, "Switch", "Sync"),
        (Kind::Tabs, "Tab", "Trends / Log"),
        (Kind::List, "List item", "Feed line B"),
        (Kind::Section, "Section header", "LIMITS"),
    ];
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    for (row, (kind, caption, text)) in rows.into_iter().enumerate() {
        let y = 69.0 + row as f32 * 40.0;
        ui::muted(&mut pane, rect(16.0, y, 142.0, 26.0), caption);
        let width = match kind {
            Kind::Button | Kind::Primary | Kind::Destructive => 120.0,
            Kind::Segments => 174.0,
            _ => 150.0,
        };
        let bounds = rect(166.0, if matches!(kind, Kind::Tabs) { y - 1.0 } else { y }, width, if matches!(kind, Kind::Tabs) { 28.0 } else { 26.0 });
        let parent = pane.reserve(bounds, if matches!(kind, Kind::Tabs) { Fit::Fill } else { Fit::Compact });
        {
            let mut pane = GridBuilder::new(pane.tree, parent, width, bounds.height, Surface::None).with_offset(-bounds.x, -bounds.y);
            if matches!(kind, Kind::Icons | Kind::Check | Kind::Switch) {
                pane.fixed_columns();
            }

            match kind {
                Kind::Button => {
                    ui::button(&mut pane, bounds, text, actions, Command::Acknowledge);
                }

                Kind::Primary => ui::tone(&mut pane, bounds, text, ButtonTone::Primary, actions, Command::Sequence),
                Kind::Destructive => ui::tone(&mut pane, bounds, text, ButtonTone::Destructive, actions, Command::Dialog(DialogKind::Trip)),
                Kind::Icons => {
                    for (index, (icon, caption, command)) in [
                        (halcyon::core::icon::IconId::REFRESH, "Reset sample controls", Command::Revert(Group::Anatomy)),
                        (halcyon::core::icon::IconId::FILTER, "Filter alarm points", Command::PointFilter(super::super::model::Filter::Alarms)),
                        (halcyon::core::icon::IconId::PAUSE, "Pause live update", Command::Pause),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui::icon_button(&mut pane, rect(166.0 + index as f32 * 32.0, y, 26.0, 26.0), icon, caption, actions, command);
                    }
                }

                Kind::Text => {
                    fields.text(&mut pane, bounds, "anatomy.tag", text, true);
                }

                Kind::Number => {
                    fields.spin(&mut pane, bounds, "anatomy.speed", 1450, 0, 3000, "rpm");
                }

                Kind::Dropdown => {
                    fields.choice(&mut pane, bounds, "anatomy.mode", &["Manual", "Auto", "Cascade"], 2);
                }
                Kind::Search => {
                    fields.search(&mut pane, bounds, "anatomy.search", text);
                }

                Kind::Slider => {
                    fields.slider(&mut pane, rect(bounds.x, y, 107.0, 26.0), "anatomy.slider", 62.0, 0.0, 100.0, 1);
                    let value = ui::label(&mut pane, rect(bounds.x + 113.0, y, 37.0, 26.0), "62%");
                    fields
                        .ui
                        .dynamic(value, |model| format!("{:.0}%", model.fields[&FieldKey("anatomy.slider")].value.number()));
                }

                Kind::Segments => {
                    use halcyon::widgets::segmented_control::{Segment, SegmentedControl};
                    let key = FieldKey("anatomy.segments");
                    shared
                        .lock()
                        .expect("anatomy mode")
                        .register(key, Group::Anatomy, Value::Choice(0), super::super::model::Rule::Choice(3));
                    let sender = actions.clone();
                    let control = SegmentedControl::new(["Auto", "Man", "Off"].map(Segment::new).to_vec(), 0)
                        .with_equal_width(true)
                        .with_fill_width(true)
                        .on_change(move |index| sender(Command::Value(key, Value::Choice(index))));
                    let handle = pane.add(rect(bounds.x, bounds.y, 174.0, bounds.height), Fit::Control, control);
                    fields.ui.projections.push(Box::new(move |tree, model| {
                        tree.update_widget(&handle, |control, effects| {
                            let selected = model.fields[&key].value.choice();
                            if control.selected() != selected {
                                control.set_selected(selected);
                                effects.invalidate_paint();
                            }
                        })
                        .expect("bounded live segment sample");
                    }));
                }

                Kind::Check => {
                    fields.check(&mut pane, rect(bounds.x, y, 25.0, 26.0), "anatomy.interlock.off", "", false);
                    fields.check(&mut pane, rect(bounds.x + 34.0, y, 116.0, 26.0), "anatomy.interlock", text, true);
                }

                Kind::Radio => {
                    fields.radios(&mut pane, bounds, "anatomy.remote", &["", "Remote"], 1);
                }

                Kind::Switch => {
                    fields.switch(&mut pane, rect(bounds.x, y, 32.0, 26.0), "anatomy.sync.off", "", false);
                    fields.switch(&mut pane, rect(bounds.x + 38.0, y, 112.0, 26.0), "anatomy.sync", text, true);
                }

                Kind::Tabs => {
                    fields.tabs(&mut pane, bounds, "anatomy.tabs", &["Trends", "Log"], 0, Group::Anatomy);
                }

                Kind::List => {
                    use halcyon::{
                        core::ordered_selection::SelectionMode,
                        widgets::{
                            list::{List, ListDecoration, ListItem},
                            tabular_view::row::RowId,
                        },
                    };
                    let id = RowId::new();
                    let mut list = List::new(SelectionMode::Single);
                    list.set_item_height(26.0);
                    let mut item = ListItem::new(id, "Feed line B");
                    item.leading = Some(ListDecoration::Icon(halcyon::core::icon::IconId::CHEVRON_RIGHT));
                    list.set_items(vec![item]).expect("one authored entry");
                    let sender = actions.clone();
                    list.set_on_choice(move |_| sender(Command::SelectAsset(1)));
                    let sender = actions.clone();
                    list.set_on_item_activated(move |_| sender(Command::SelectAsset(1)));
                    let handle = pane.add(bounds, Fit::Fill, list);
                    fields.ui.projections.push(Box::new(move |tree, model| {
                        tree.update_widget(&handle, |list, effects| {
                            if list
                                .set_selected_item((model.selected_asset == 1).then_some(id))
                                .expect("single authored subject")
                            {
                                effects.invalidate_paint();
                            }
                        })
                        .expect("single list subject projection");
                    }));
                }

                Kind::Section => {
                    let host = pane.reserve(bounds, Fit::Fill);
                    super::super::fold::bind(pane.tree, host, "anatomy.limits", "LIMITS", Group::Anatomy, true, false, shared, actions, fields.ui);
                }
            }
            pane.finish();
        }

        for (index, state) in [PreviewState::Hover, PreviewState::Focus, PreviewState::Pressed, PreviewState::Disabled]
            .into_iter()
            .enumerate()
        {
            super::super::specimens::state(&mut pane, rect(350.0 + index as f32 * 183.5, bounds.y, width, bounds.height), kind, text, state, fields.ui);
        }

        pane.seam(12.0, y + 34.0, 1076.0, 1.0);
    }

    pane.finish();
    frame.finish();
}

fn variants(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut variants = grid.scrolling(rect(660.0, 712.0, 440.0, 304.0), 298.0, Surface::Pane);
    ui::header(&mut variants, 0.0, 440.0, "Variants", "");
    for (index, (caption, labels)) in [
        ("Flat buttons", &["Reset", "Details", "Undo"][..]),
        ("Toggle group", &["Hold", "Trend", "Alarm"][..]),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 37.0 + index as f32 * 38.0;
        ui::caption(&mut variants, rect(12.0, y, 114.0, 26.0), caption);
        for (column, text) in labels.iter().enumerate() {
            let mut button = Button::with_text(*text).on_click(click(
                actions,
                match (index, column) {
                    (0, 0) => Command::Revert(Group::Anatomy),
                    (0, 1) => Command::Dialog(DialogKind::Setpoint),
                    (0, _) => Command::UndoDraft,
                    (1, 0) => Command::Pause,
                    (1, 1) => Command::Value(FieldKey("workbench.tab"), Value::Choice(2)),
                    (1, _) => Command::Value(FieldKey("workbench.tab"), Value::Choice(1)),
                    _ => unreachable!("declared variant rows"),
                },
            ));
            if index == 0 {
                button = button.with_inline_chrome();
            } else {
                button = button.with_toolbar_chrome(ToolbarButtonTone::Neutral);
            }
            let handle = variants.add(rect(132.0 + column as f32 * 98.0, y, 92.0, 26.0), Fit::Control, button);
            if index == 1 {
                ui.projections.push(Box::new(move |tree, model| {
                    let selected = match column {
                        0 => model.telemetry.paused,
                        1 => model.fields[&FieldKey("workbench.tab")].value == Value::Choice(2),
                        _ => model.fields[&FieldKey("workbench.tab")].value == Value::Choice(1),
                    };
                    tree.update_widget(&handle, |button, effects| {
                        if button.set_toolbar_chrome(
                            ToolbarButtonTone::Neutral,
                            Some(ProductSelectionFact {
                                owner: ProductAppearanceOwner(0x435256),
                                selected,
                            }),
                        ) {
                            effects.invalidate_paint();
                        }
                    })
                    .expect("state-backed variant toolbar");
                }));
            }
        }
    }

    ui::caption(&mut variants, rect(12.0, 113.0, 114.0, 26.0), "Split button");
    let (handle, sink) = dropdown_menu_handle();
    let mut acknowledge = DropdownMenu::new(handle, "Acknowledge actions").with_icon_trigger(IconId::CHEVRON_DOWN, IconId::CHEVRON_DOWN);
    acknowledge.set_actions(
        ["Acknowledge all", "Shelve for 1 h"]
            .into_iter()
            .enumerate()
            .map(|(index, label)| MenuItem::ActionRow {
                id:       index as u32 + 1,
                label:    label.into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            })
            .collect(),
    );
    let row = variants.add(rect(132.0, 113.0, 296.0, 26.0), Fit::Fill, Flex::row().with_spacing(0.0));
    let row = variants.tree.resolve_widget(&row).expect("ordinary split-action row");
    install(
        variants.tree,
        row,
        widget(Button::with_text("Acknowledge all").on_click(click(actions, Command::AcknowledgeAll))).with_flex(FlexParams::flexible(1.0)),
    )
    .expect("split primary action");
    install(variants.tree, row, widget(acknowledge).with_flex(FlexParams::fixed(26.0))).expect("split menu trigger");
    ui.menus.push((sink, vec![Command::AcknowledgeAll, Command::Shelve]));

    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    ui::caption(&mut variants, rect(12.0, 151.0, 114.0, 26.0), "Mixed check");
    let (selected, total) = shared.lock().expect("equipment membership").equipment_summary();
    let sender = actions.clone();
    let aggregate = variants.add(
        rect(132.0, 151.0, 150.0, 26.0),
        Fit::Control,
        AggregateCheckbox::new(AggregateSummary::new(selected, total).expect("actual membership counts"))
            .with_label("All trains")
            .on_request(move |target| sender(Command::EquipmentGroup(target))),
    );
    fields.ui.projections.push(Box::new(move |tree, model| {
        let (selected, total) = model.equipment_summary();
        tree.request_aggregate_summary(&aggregate, AggregateSummary::new(selected, total).expect("actual membership counts"))
            .expect("projected equipment aggregate");
    }));
    fields.check(&mut variants, rect(290.0, 151.0, 138.0, 26.0), "variant.bypass", "Bypass", false);
    ui::caption(&mut variants, rect(12.0, 189.0, 114.0, 26.0), "Solid danger");
    ui::tone(&mut variants, rect(132.0, 189.0, 160.0, 26.0), "Confirm trip", ButtonTone::Danger, actions, Command::Dialog(DialogKind::Trip));
    ui::button(&mut variants, rect(300.0, 189.0, 128.0, 26.0), "Cancel", actions, Command::Revert(Group::Trip));
    ui::caption(&mut variants, rect(12.0, 227.0, 114.0, 26.0), "Command");
    ui::button(&mut variants, rect(132.0, 227.0, 180.0, 26.0), "Start / stop sequence", actions, Command::Sequence);
    let status = ui::muted(&mut variants, rect(320.0, 227.0, 108.0, 26.0), "Armed");
    fields
        .ui
        .dynamic(status, |model| if model.sequence_running { "Running".into() } else { "Armed".into() });
    ui::caption(&mut variants, rect(12.0, 265.0, 114.0, 26.0), "Read-only");
    ui::label(&mut variants, rect(132.0, 265.0, 296.0, 26.0), "K21-004417");
    variants.finish();
}

fn menus(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    const SHORTCUTS: [&str; 6] = ["Enter", "Ctrl+T", "Ctrl+K", "", "Shift+I", ""];
    let bounds = rect(1100.0, 0.0, 820.0, 267.0);
    let parent = grid.reserve(bounds, Fit::FixedHeight);
    let mut frame = GridBuilder::new(grid.tree, parent, bounds.width, bounds.height, Surface::Pane);
    ui::header(&mut frame, 0.0, 820.0, "Menus and tooltips", "");
    let mut pane = frame.scrolling(rect(0.0, 30.0, 820.0, 237.0), 820.0, Surface::Pane).with_offset(0.0, -30.0);
    pane.fixed_rows();
    let mut column = pane.rigid(rect(1.0, 42.0, 252.0, 225.0), Surface::None).with_offset(-1.0, -42.0);
    use halcyon::{model::selection_resolver::OptionId, widgets::combo_box::ChoiceMenuRow};
    let rows = [
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(101),
            label:    "Flow control",
            trailing: Some("FIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(407),
            label:    "Pressure control",
            trailing: Some("PIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(907),
            label:    "Level control",
            trailing: Some("LIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(1501),
            label:    "Temperature control",
            trailing: Some("TIC"),
        },
        ChoiceMenuRow::Separator,
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(2207),
            label:    "Ratio control",
            trailing: None,
        },
        ChoiceMenuRow::Unavailable { label: "Override" },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(4001),
            label:    "Manual output",
            trailing: None,
        },
    ];
    let binding = Fields {
        shared,
        actions,
        ui,
        group: Group::Session,
    }
    .menu_choice(&mut column, rect(13.0, 42.0, 230.0, 26.0), "menu.control", &rows, OptionId::from_raw(407));
    let control = binding.control;
    let offer = binding.offer;
    let mut retained = ui.while_popup_closed(&mut column, rect(13.0, 71.0, 230.0, 182.0), move |tree| {
        tree.read_widget(&control, |combo| combo.is_popup_visible()).expect("current control menu")
    });
    let send = actions.clone();
    let requested = offer.clone();
    let mut choices = halcyon::widgets::choice_list::ChoiceList::new(&rows)
        .expect("ordinary choice offer")
        .on_activate(move |id| {
            if let Some(ordinal) = requested.ordinal(id) {
                send(Command::Value(FieldKey("menu.control"), Value::Choice(ordinal)));
            }
        });
    choices
        .set_current(Some(offer.id(shared.lock().expect("menu value").fields[&FieldKey("menu.control")].value.choice())))
        .expect("initial menu choice");
    let choices = retained.add(rect(13.0, 71.0, 230.0, 182.0), Fit::Fill, choices);
    ui.projections.push(Box::new(move |tree, model| {
        let current = offer.id(model.fields[&FieldKey("menu.control")].value.choice());
        tree.update_widget(&choices, |list, effects| {
            if list.set_current(Some(current)).expect("offered control identity") {
                effects.invalidate_paint();
            }
        })
        .expect("retained control list");
    }));
    retained.finish();
    column.finish();
    let commands = [
        ("Open faceplate", Command::Dialog(DialogKind::Setpoint)),
        ("Add to trend", Command::ShowTrends),
        ("Acknowledge alarm", Command::Acknowledge),
        ("Shelve for 1 h", Command::Shelve),
        ("Inhibit", Command::Inhibit),
        ("Force output", Command::Notice("Force output is unavailable in this sample.")),
    ];
    let (controller, sink) = dropdown_menu_handle();
    let mut column = pane.rigid(rect(253.0, 42.0, 242.0, 225.0), Surface::None).with_offset(-253.0, -42.0);
    let mut trigger = DropdownMenu::new(controller.clone(), "Actions");
    let mut items = Vec::new();
    for (index, (label, _)) in commands.iter().enumerate() {
        if matches!(index, 2 | 4) {
            items.push(MenuItem::Separator);
        }
        items.push(MenuItem::ActionRow {
            id:       index as u32 + 1,
            label:    (*label).into(),
            icon:     None,
            shortcut: (!SHORTCUTS[index].is_empty()).then(|| SHORTCUTS[index].into()),
            disabled: index == 5,
            submenu:  None,
        });
    }
    trigger.set_actions(items.clone());
    column.add(rect(263.0, 42.0, 220.0, 26.0), Fit::Control, trigger);
    ui.menus.push((sink, commands.iter().map(|(_, command)| command.clone()).collect()));
    let mut retained = ui.while_popup_closed(&mut column, rect(263.0, 71.0, 220.0, 164.0), move |_| controller.borrow().is_open());
    let send = actions.clone();
    let commands = commands.map(|(_, command)| command);
    let list = halcyon::widgets::menu_list::MenuList::new(&items)
        .expect("ordinary command offer")
        .on_activate(move |id| {
            if let Some(command) = id.checked_sub(1).and_then(|index| commands.get(index as usize)) {
                send(command.clone());
            }
        });
    retained.add(rect(263.0, 71.0, 220.0, 164.0), Fit::Fill, list);
    retained.finish();
    column.finish();
    use halcyon::{
        core::{
            composition::{flex, mount, underlay, widget},
            layout::{Alignment, EdgeInsets, FlexParams, Justification},
        },
        widgets::{divider::Divider, flex::Flex, label::LabelColorRole, readout::ValueReadout, tooltip_surface::InlineHint},
    };
    let parent = pane.reserve(rect(503.0, 42.0, 305.0, 143.0), Fit::Rigid);
    let [range, high, updated] = [("Range", "0–16", "bar"), ("High limit", "12.50", "bar"), ("Updated", "12:54:08", "")]
        .map(|(key, value, unit)| ValueReadout::new(value, unit).expect("hint reading").with_row_caption(key).expect("hint key"));
    mount(
        pane.tree,
        parent,
        underlay(
            widget(InlineHint::surface()),
            flex(
                Flex::column().with_align_items(Alignment::Stretch).with_padding(EdgeInsets {
                    left:   10.0,
                    right:  10.0,
                    top:    7.0,
                    bottom: 10.0,
                }),
                (
                    flex(Flex::row().with_align_items(Alignment::Center), (widget(Label::new("PIC-2041")),)).with_flex(FlexParams::fixed(24.0)),
                    flex(
                        Flex::row().with_align_items(Alignment::Center),
                        (widget(
                            Label::new("Discharge header pressure")
                                .with_size(12.0)
                                .with_color_role(LabelColorRole::Secondary),
                        ),),
                    )
                    .with_flex(FlexParams::fixed(25.0)),
                    widget(Divider::horizontal()),
                    widget(range).with_flex(FlexParams::fixed(25.0)),
                    widget(high).with_flex(FlexParams::fixed(25.0)),
                    widget(updated).with_flex(FlexParams::fixed(25.0)),
                ),
            ),
        ),
    )
    .expect("ordinary retained information hint");
    const PAUSE_CAPTION: &str = "Pause live update";
    let parent = pane.reserve(rect(503.0, 190.0, 305.0, 57.0), Fit::Rigid);
    let (line, (choice,)) = mount(
        pane.tree,
        parent,
        flex(
            Flex::column().with_spacing(4.0).with_align_items(Alignment::Stretch),
            (
                widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center))
                    .with_flex(FlexParams::fixed(26.0))
                    .capture(),
                flex(
                    Flex::row().with_justify_content(Justification::End).with_align_items(Alignment::Center),
                    (widget(Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary)).capture(),),
                )
                .with_flex(FlexParams::fixed(27.0)),
            ),
        ),
    )
    .expect("live pause and passive hint");
    let line = pane.tree.resolve_widget(&line).expect("pause row");
    ui::icon_button_in(pane.tree, line, halcyon::core::icon::IconId::PAUSE, PAUSE_CAPTION, actions, Command::Pause);
    mount(pane.tree, line, widget(InlineHint::new(PAUSE_CAPTION)).with_flex(FlexParams::new(0.0, 0.0, 0.0))).expect("visible pause hint");
    ui.dynamic(choice, move |model| {
        format!(
            "{}{}",
            if model
                .shelved_until
                .is_some_and(|until| model.telemetry.samples.back().expect("sample clock").seconds < until)
            {
                " · Shelved"
            } else {
                ""
            },
            if model.inhibited { " · Inhibited" } else { "" }
        )
    });
    pane.finish();
    frame.finish();
}

fn signals(grid: &mut GridBuilder<'_>, actions: &Actions) {
    use halcyon::{
        core::{
            composition::{mount, widget},
            layout::{Alignment, FlexParams},
        },
        engines::cell_source::Severity,
        widgets::{flex::Flex, label::Label, readout::StatusBadge},
    };
    let mut pane = pane(grid, rect(1100.0, 267.0, 820.0, 285.0), Surface::Pane);
    ui::header(&mut pane, 0.0, 820.0, "State and alarm indicators", "");
    for (index, caption) in ["Alarm priority", "State tag", "Inline state"].iter().enumerate() {
        let y = 43.0 + index as f32 * 28.0;
        ui::muted(&mut pane, rect(13.0, y, 140.0, 26.0), *caption);
    }

    for (index, text) in ["Critical", "Warning", "Advisory"].into_iter().enumerate() {
        pane.add(
            rect(160.0 + index as f32 * 160.0, 43.0, 24.0, 26.0),
            Fit::Center,
            halcyon::widgets::readout::PriorityBadge::new(
                [
                    halcyon::widgets::readout::Priority::Critical,
                    halcyon::widgets::readout::Priority::Warning,
                    halcyon::widgets::readout::Priority::Advisory,
                ][index],
            ),
        );
        ui::label(&mut pane, rect(190.0 + index as f32 * 160.0, 43.0, 116.0, 26.0), text);
    }

    let parent = pane.reserve(rect(160.0, 71.0, 648.0, 26.0), Fit::Fill);
    let tags = mount(pane.tree, parent, widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture()).expect("natural status-tag row");
    let tags = pane.tree.resolve_widget(&tags).expect("status row identity");
    for (text, severity) in [
        ("TRIPPED", Severity::Error),
        ("HIGH", Severity::Warning),
        ("RUNNING", Severity::Success),
        ("STANDBY", Severity::Neutral),
        ("MAINTENANCE", Severity::Info),
        ("OFFLINE", Severity::Neutral),
    ] {
        mount(pane.tree, tags, widget(StatusBadge::new(text).with_severity(severity))).expect("ordinary status badge");
    }

    let parent = pane.reserve(rect(160.0, 99.0, 648.0, 26.0), Fit::Fill);
    let inline =
        mount(pane.tree, parent, widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture()).expect("natural inline-state row");
    let inline = pane.tree.resolve_widget(&inline).expect("inline state identity");
    for (text, severity, outline) in [
        ("Online", Severity::Success, false),
        ("Degraded", Severity::Warning, false),
        ("Fault", Severity::Error, false),
        ("Idle", Severity::Neutral, false),
        ("No data", Severity::Neutral, true),
    ] {
        mount(pane.tree, inline, widget(halcyon::widgets::readout::StatusMarker::new(severity).with_outline(outline)).with_flex(FlexParams::fixed(8.0)))
            .expect("explicit status square");
        mount(pane.tree, inline, widget(Label::new(text).with_size(12.0))).expect("status caption");
    }

    ui::muted(&mut pane, rect(13.0, 127.0, 140.0, 26.0), "Progress");
    for (x, text, value) in [(160.0, "Calibrating 64%", 0.64), (488.0, "Complete", 1.0)] {
        ui::muted(&mut pane, rect(x, 123.0, 300.0, 20.0), text);
        pane.add(rect(x, 146.0, 300.0, 6.0), Fit::Fill, ProgressBar::new().with_value(value));
    }

    for (index, (text, severity, command)) in [
        ("High-high pressure   PIC-2041 · 14.82 bar > 14.00", Severity::Error, Command::Dialog(DialogKind::Setpoint)),
        ("Bearing temperature high   TI-1180 · 86.4 °C", Severity::Warning, Command::AcknowledgeAll),
        ("Historian sync delayed by 40 s   ·   Details", Severity::Info, Command::Value(FieldKey("workbench.tab"), Value::Choice(3))),
    ]
    .into_iter()
    .enumerate()
    {
        use halcyon::{
            core::{composition::widget, layout::FlexParams},
            widgets::{
                flex::MessageBandStyle,
                readout::{Priority, PriorityBadge},
            },
        };
        let style = match severity {
            Severity::Error => MessageBandStyle::SolidCritical,
            Severity::Warning => MessageBandStyle::Warning,
            _ => MessageBandStyle::Notice,
        };
        let label = widget(Label::new(text).with_feedback_ink(style.foreground())).with_flex(FlexParams::new(1.0, 1.0, 1.0));
        let timestamp = widget(
            Label::new(["12:54:08", "12:53:40", "12:53:28"][index])
                .with_size(12.0)
                .with_feedback_ink(style.foreground()),
        )
        .with_flex(FlexParams::new(0.0, 0.0, 0.0));
        let action = widget(Button::with_text(if index == 1 { "Acknowledge" } else { "Details" }).on_click(super::super::commands::click(actions, command)))
            .with_flex(FlexParams::new(0.0, 0.0, 0.0));
        let bounds = rect(13.0, 160.0 + index as f32 * 40.0, 795.0, 32.0);
        if index < 2 {
            let badge = PriorityBadge::new(if index == 0 { Priority::Critical } else { Priority::Warning });
            ui::message_band(
                &mut pane,
                bounds,
                style,
                (widget(if index == 0 { badge.on_solid() } else { badge }).with_flex(FlexParams::new(0.0, 0.0, 0.0)), label, timestamp, action),
            );
        } else {
            ui::message_band(&mut pane, bounds, style, (label, timestamp, action));
        }
    }

    pane.finish();
}
