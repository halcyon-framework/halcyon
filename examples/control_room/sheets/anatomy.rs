//! Live controls beside explicit, noninteractive comparative state specimens.

use halcyon::{
    core::{
        layout::Axis,
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::flex::SurfaceRole,
};

mod cells;

use super::super::{
    commands::{Actions, Command, DialogKind, click},
    compose,
    model::{FieldKey, Group, Shared, Value},
    specimens::Kind,
    ui::{self, Fields, Ui},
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

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use compose::panes::Divider;
    let (left, right) = ui
        .panes
        .split(tree, parent, Divider::AnatomyColumns, Axis::Horizontal, (1100.0, 820.0), (660.0, 480.0));
    let (matrix, lower) = ui
        .panes
        .split(tree, left, Divider::AnatomyControls, Axis::Vertical, (712.0, 304.0), (420.0, 220.0));
    let (table, variants_pane) = ui
        .panes
        .split(tree, lower, Divider::AnatomyCells, Axis::Horizontal, (660.0, 440.0), (360.0, 300.0));
    controls(tree, matrix, shared, actions, ui);
    cells::mount(tree, table, shared, actions, ui);
    variants(tree, variants_pane, shared, actions, ui);
    let (menus_pane, rest) = ui
        .panes
        .split(tree, right, Divider::AnatomyMenus, Axis::Vertical, (267.0, 749.0), (267.0, 410.0));
    let (indicators, workbench) = ui
        .panes
        .split(tree, rest, Divider::AnatomyWorkbench, Axis::Vertical, (285.0, 464.0), (170.0, 240.0));
    menus(tree, menus_pane, shared, actions, ui);
    signals(tree, indicators, actions);
    super::workbench::mount(tree, workbench, shared, actions, ui);
}

fn controls(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use halcyon::{
        core::layout::Alignment,
        widgets::{
            form_row::{FormCaptionReserve, FormCaptionStyle},
            label::{Label, LabelColorRole},
        },
    };
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Controls and states", "Each row shows one control across five states");
    let pane = compose::scroll(
        tree,
        frame,
        FlexParams::new(1.0, 1.0, 1.0),
        halcyon::core::math::Size::new(1100.0, 672.0),
        Flex::column().with_align_items(Alignment::Stretch),
    );
    let pane = compose::column(tree, pane, FlexParams::new(0.0, 0.0, 0.0), 0.0);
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
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(rows.iter().map(|(_, caption, _)| *caption), style.clone()).expect("matrix captions");
    let mut matrix = ui::FormRows::reserved(tree, pane, reserve, style, 16.0).with_row_height(40.0, 6.0);
    matrix.add_sized(
        "",
        32.0,
        halcyon::core::composition::flex(
            Flex::row().with_spacing(13.5).with_align_items(Alignment::Center),
            (
                widget(Label::new("NORMAL").with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(Label::new("HOVER").with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(Label::new("FOCUS").with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(Label::new("PRESSED / ACTIVE").with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
                widget(Label::new("DISABLED").with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
            ),
        ),
    );
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    for (kind, caption, text) in rows {
        let columns = matrix.add(
            caption,
            halcyon::core::composition::flex(
                Flex::row().with_spacing(13.5).with_align_items(Alignment::Center),
                (
                    widget(Flex::column().with_align_items(Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                ),
            ),
        );
        let tree = &mut *matrix.tree;
        let pane = tree.resolve_widget(&columns.0).expect("live matrix column");
        {
            match kind {
                Kind::Button => {
                    ui::button(tree, pane, text, actions, Command::Acknowledge);
                }

                Kind::Primary => ui::tone(tree, pane, text, ButtonTone::Primary, actions, Command::Sequence),
                Kind::Destructive => ui::tone(tree, pane, text, ButtonTone::Destructive, actions, Command::Dialog(DialogKind::Trip)),
                Kind::Icons => {
                    let icons = compose::row(tree, pane, FlexParams::fixed(26.0), 6.0);
                    for (icon, caption, command) in [
                        (halcyon::core::icon::IconId::REFRESH, "Reset sample controls", Command::Revert(Group::Anatomy)),
                        (halcyon::core::icon::IconId::FILTER, "Filter alarm points", Command::PointFilter(super::super::model::Filter::Alarms)),
                        (halcyon::core::icon::IconId::PAUSE, "Pause live update", Command::Pause),
                    ]
                    .into_iter()
                    {
                        ui::icon_button(tree, icons, icon, caption, actions, command);
                    }
                }

                Kind::Text => {
                    fields.text(tree, pane, "anatomy.tag", text, true);
                }

                Kind::Number => {
                    fields.spin(tree, pane, "anatomy.speed", 1450, 0, 3000, "rpm");
                }

                Kind::Dropdown => {
                    fields.choice(tree, pane, "anatomy.mode", &["Manual", "Auto", "Cascade"], 2);
                }
                Kind::Search => {
                    fields.search(tree, pane, "anatomy.search", text);
                }

                Kind::Slider => {
                    let slider_line = compose::row(tree, pane, FlexParams::fixed(26.0), 6.0);
                    fields.slider(tree, slider_line, "anatomy.slider", 62.0, 0.0, 100.0, 1);
                    let value = ui::label(tree, slider_line, "62%");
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
                    let handle = compose::put(tree, pane, control, FlexParams::fixed(26.0));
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
                    let pane = compose::row(tree, pane, FlexParams::fixed(26.0), 10.0);
                    fields.check(tree, pane, "anatomy.interlock.off", "", false);
                    fields.check(tree, pane, "anatomy.interlock", text, true);
                }

                Kind::Radio => {
                    fields.radios_with("anatomy.remote", &["", "Remote"], 1, |control| compose::put(tree, pane, control, FlexParams::fixed(26.0)));
                }

                Kind::Switch => {
                    let pane = compose::row(tree, pane, FlexParams::fixed(26.0), 6.0);
                    fields.switch(tree, pane, "anatomy.sync.off", "", false);
                    fields.switch(tree, pane, "anatomy.sync", text, true);
                }

                Kind::Tabs => {
                    fields.tabs(tree, pane, "anatomy.tabs", &["Trends", "Log"], 0, Group::Anatomy);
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
                    let handle = compose::put(tree, pane, list, FlexParams::fixed(26.0));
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
                    super::super::fold::bind(tree, pane, "anatomy.limits", "LIMITS", Group::Anatomy, true, false, shared, actions, fields.ui);
                }
            }
        }

        for (column, state) in [columns.1, columns.2, columns.3, columns.4].into_iter().zip([
            PreviewState::Hover,
            PreviewState::Focus,
            PreviewState::Pressed,
            PreviewState::Disabled,
        ]) {
            let parent = tree.resolve_widget(&column).expect("state matrix column");
            super::super::specimens::state(tree, parent, kind, text, state, fields.ui);
        }
    }
}

fn variants(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Variants", "");
    let body = compose::body(tree, frame);
    let mut rows = ui::FormRows::new(
        tree,
        body,
        &[
            "Flat buttons",
            "Toggle group",
            "Split button",
            "Mixed check",
            "Solid danger",
            "Command",
            "Read-only",
        ],
    )
    .with_row_height(38.0, 6.0);
    for (index, (caption, labels)) in [("Flat buttons", ["Reset", "Details", "Undo"]), ("Toggle group", ["Hold", "Trend", "Alarm"])]
        .into_iter()
        .enumerate()
    {
        let line = rows.flow(caption);
        for (column, text) in labels.into_iter().enumerate() {
            let command = match (index, column) {
                (0, 0) => Command::Revert(Group::Anatomy),
                (0, 1) => Command::Dialog(DialogKind::Setpoint),
                (0, _) => Command::UndoDraft,
                (1, 0) => Command::Pause,
                (1, 1) => Command::Value(FieldKey("workbench.tab"), Value::Choice(2)),
                _ => Command::Value(FieldKey("workbench.tab"), Value::Choice(1)),
            };
            let button = Button::with_text(text).on_click(click(actions, command));
            let button = if index == 0 {
                button.with_inline_chrome()
            } else {
                button.with_toolbar_chrome(ToolbarButtonTone::Neutral)
            };
            let handle = compose::put(rows.tree, line, button, FlexParams::new(1.0, 1.0, 1.0));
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
    let split = rows.add("Split button", widget(Flex::row().with_spacing(0.0)).capture());
    let split = rows.tree.resolve_widget(&split).expect("split action row");
    install(
        rows.tree,
        split,
        widget(Button::with_text("Acknowledge all").on_click(click(actions, Command::AcknowledgeAll))).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
    )
    .expect("split primary action");
    let (handle, sink) = dropdown_menu_handle();
    let mut menu = DropdownMenu::new(handle, "Acknowledge actions").with_icon_trigger(IconId::CHEVRON_DOWN, IconId::CHEVRON_DOWN);
    menu.set_actions(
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
    install(rows.tree, split, widget(menu).with_flex(FlexParams::fixed(26.0))).expect("split menu trigger");
    ui.menus.push((sink, vec![Command::AcknowledgeAll, Command::Shelve]));
    let mixed = rows.flow("Mixed check");
    let (selected, total) = shared.lock().expect("equipment membership").equipment_summary();
    let sender = actions.clone();
    let aggregate = compose::put(
        rows.tree,
        mixed,
        AggregateCheckbox::new(AggregateSummary::new(selected, total).expect("actual membership counts"))
            .with_label("All trains")
            .on_request(move |target| sender(Command::EquipmentGroup(target))),
        FlexParams::default(),
    );
    ui.projections.push(Box::new(move |tree, model| {
        let (selected, total) = model.equipment_summary();
        tree.request_aggregate_summary(&aggregate, AggregateSummary::new(selected, total).expect("actual membership counts"))
            .expect("projected equipment aggregate");
    }));
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    fields.check(rows.tree, mixed, "variant.bypass", "Bypass", false);
    let danger = rows.flow("Solid danger");
    ui::tone(rows.tree, danger, "Confirm trip", ButtonTone::Danger, actions, Command::Dialog(DialogKind::Trip));
    ui::button(rows.tree, danger, "Cancel", actions, Command::Revert(Group::Trip));
    let command = rows.flow("Command");
    ui::button(rows.tree, command, "Start / stop sequence", actions, Command::Sequence);
    let status = ui::muted(rows.tree, command, "Armed");
    fields
        .ui
        .dynamic(status, |model| if model.sequence_running { "Running".into() } else { "Armed".into() });
    rows.add("Read-only", widget(Label::new("K21-004417")));
}

fn menus(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    const SHORTCUTS: [&str; 6] = ["Enter", "Ctrl+T", "Ctrl+K", "", "Shift+I", ""];
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "Menus and tooltips", "");
    let pane = compose::scroll(
        tree,
        frame,
        FlexParams::new(1.0, 1.0, 1.0),
        halcyon::core::math::Size::new(820.0, 237.0),
        Flex::row()
            .with_spacing(20.0)
            .with_align_items(halcyon::core::layout::Alignment::Start)
            .with_padding(halcyon::core::layout::EdgeInsets {
                left:   13.0,
                right:  12.0,
                top:    12.0,
                bottom: 14.0,
            }),
    );
    let column =
        compose::flow(tree, pane, Flex::column().with_spacing(3.0).with_align_items(halcyon::core::layout::Alignment::Stretch), FlexParams::fixed(230.0));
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
    .menu_choice(tree, column, "menu.control", &rows, OptionId::from_raw(407));
    let control = binding.control;
    let offer = binding.offer;
    let retained = ui.while_popup_closed(tree, column, FlexParams::fixed(182.0), move |tree| {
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
    let choices = compose::put(tree, retained, choices, FlexParams::default());
    ui.projections.push(Box::new(move |tree, model| {
        let current = offer.id(model.fields[&FieldKey("menu.control")].value.choice());
        tree.update_widget(&choices, |list, effects| {
            if list.set_current(Some(current)).expect("offered control identity") {
                effects.invalidate_paint();
            }
        })
        .expect("retained control list");
    }));
    let commands = [
        ("Open faceplate", Command::Dialog(DialogKind::Setpoint)),
        ("Add to trend", Command::ShowTrends),
        ("Acknowledge alarm", Command::Acknowledge),
        ("Shelve for 1 h", Command::Shelve),
        ("Inhibit", Command::Inhibit),
        ("Force output", Command::Notice("Force output is unavailable in this sample.")),
    ];
    let (controller, sink) = dropdown_menu_handle();
    let column =
        compose::flow(tree, pane, Flex::column().with_spacing(3.0).with_align_items(halcyon::core::layout::Alignment::Stretch), FlexParams::fixed(220.0));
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
    compose::put(tree, column, trigger, FlexParams::fixed(26.0));
    ui.menus.push((sink, commands.iter().map(|(_, command)| command.clone()).collect()));
    let retained = ui.while_popup_closed(tree, column, FlexParams::fixed(164.0), move |_| controller.borrow().is_open());
    let send = actions.clone();
    let commands = commands.map(|(_, command)| command);
    let list = halcyon::widgets::menu_list::MenuList::new(&items)
        .expect("ordinary command offer")
        .on_activate(move |id| {
            if let Some(command) = id.checked_sub(1).and_then(|index| commands.get(index as usize)) {
                send(command.clone());
            }
        });
    compose::put(tree, retained, list, FlexParams::default());
    use halcyon::{
        core::{
            composition::{flex, mount, underlay, widget},
            layout::{Alignment, EdgeInsets, FlexParams, Justification},
        },
        widgets::{divider::Divider, flex::Flex, label::LabelColorRole, readout::ValueReadout, tooltip_surface::InlineHint},
    };
    let hints = compose::column(tree, pane, FlexParams::new(1.0, 1.0, 305.0), 5.0);
    let parent = hints;
    let [range, high, updated] = [("Range", "0–16", "bar"), ("High limit", "12.50", "bar"), ("Updated", "12:54:08", "")]
        .map(|(key, value, unit)| ValueReadout::new(value, unit).expect("hint reading").with_row_caption(key).expect("hint key"));
    mount(
        tree,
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
        )
        .with_flex(FlexParams::fixed(143.0)),
    )
    .expect("ordinary retained information hint");
    const PAUSE_CAPTION: &str = "Pause live update";
    let parent = hints;
    let (line, (choice,)) = mount(
        tree,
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
        )
        .with_flex(FlexParams::fixed(57.0)),
    )
    .expect("live pause and passive hint");
    let line = tree.resolve_widget(&line).expect("pause row");
    ui::icon_button(tree, line, halcyon::core::icon::IconId::PAUSE, PAUSE_CAPTION, actions, Command::Pause);
    mount(tree, line, widget(InlineHint::new(PAUSE_CAPTION)).with_flex(FlexParams::new(0.0, 0.0, 0.0))).expect("visible pause hint");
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
}

fn signals(tree: &mut WidgetTree, parent: NodeId, actions: &Actions) {
    use halcyon::{
        engines::cell_source::Severity,
        widgets::{
            flex::MessageBandStyle,
            readout::{Priority, PriorityBadge, StatusBadge},
        },
    };
    let frame = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, frame, "State and alarm indicators", "");
    let content = compose::body(tree, frame);
    let pane = compose::padded(tree, content, FlexParams::default(), compose::inset(13.0, 13.0), 0.0);
    {
        let mut rows = ui::FormRows::styled(
            tree,
            pane,
            &["Alarm priority", "State tag", "Inline state", "Progress"],
            halcyon::widgets::form_row::FormCaptionStyle::default(),
            0.0,
        )
        .with_row_height(28.0, 1.0);
        let line = rows.flow("Alarm priority");
        for (text, priority) in [
            ("Critical", Priority::Critical),
            ("Warning", Priority::Warning),
            ("Advisory", Priority::Advisory),
        ] {
            compose::put(rows.tree, line, PriorityBadge::new(priority), FlexParams::fixed(16.0));
            compose::put(rows.tree, line, Label::new(text), FlexParams::new(1.0, 1.0, 1.0));
        }
        let tags = rows.flow("State tag");
        for (text, severity) in [
            ("TRIPPED", Severity::Error),
            ("HIGH", Severity::Warning),
            ("RUNNING", Severity::Success),
            ("STANDBY", Severity::Neutral),
            ("MAINTENANCE", Severity::Info),
            ("OFFLINE", Severity::Neutral),
        ] {
            compose::put(rows.tree, tags, StatusBadge::new(text).with_severity(severity), FlexParams::default());
        }
        let inline = rows.flow("Inline state");
        for (text, severity, outline) in [
            ("Online", Severity::Success, false),
            ("Degraded", Severity::Warning, false),
            ("Fault", Severity::Error, false),
            ("Idle", Severity::Neutral, false),
            ("No data", Severity::Neutral, true),
        ] {
            compose::put(rows.tree, inline, halcyon::widgets::readout::StatusMarker::new(severity).with_outline(outline), FlexParams::fixed(8.0));
            compose::put(rows.tree, inline, Label::new(text).with_size(12.0), FlexParams::default());
        }
        let progress = rows.add_sized("Progress", 29.0, widget(Flex::row().with_spacing(12.0)).capture());
        let progress = rows.tree.resolve_widget(&progress).expect("progress row");
        for (text, value) in [("Calibrating 64%", 0.64), ("Complete", 1.0)] {
            let item = compose::column(rows.tree, progress, FlexParams::new(1.0, 1.0, 1.0), 3.0);
            compose::put(rows.tree, item, Label::new(text).with_size(12.0), FlexParams::fixed(20.0));
            compose::put(rows.tree, item, ProgressBar::new().with_value(value), FlexParams::fixed(6.0));
        }
    }
    let bands = compose::padded(
        tree,
        pane,
        FlexParams::default(),
        halcyon::core::layout::EdgeInsets {
            left:   0.0,
            right:  0.0,
            top:    4.0,
            bottom: 0.0,
        },
        8.0,
    );
    for (index, (text, severity, command)) in [
        ("High-high pressure   PIC-2041 · 14.82 bar > 14.00", Severity::Error, Command::Dialog(DialogKind::Setpoint)),
        ("Bearing temperature high   TI-1180 · 86.4 °C", Severity::Warning, Command::AcknowledgeAll),
        ("Historian sync delayed by 40 s   ·   Details", Severity::Info, Command::Value(FieldKey("workbench.tab"), Value::Choice(3))),
    ]
    .into_iter()
    .enumerate()
    {
        let style = match severity {
            Severity::Error => MessageBandStyle::SolidCritical,
            Severity::Warning => MessageBandStyle::Warning,
            _ => MessageBandStyle::Notice,
        };
        let label = widget(Label::new(text).with_feedback_ink(style.foreground())).with_flex(FlexParams::new(1.0, 1.0, 1.0));
        let stamp = widget(
            Label::new(["12:54:08", "12:53:40", "12:53:28"][index])
                .with_size(12.0)
                .with_feedback_ink(style.foreground()),
        )
        .with_flex(FlexParams::new(0.0, 0.0, 0.0));
        let action = widget(Button::with_text(if index == 1 { "Acknowledge" } else { "Details" }).on_click(click(actions, command)))
            .with_flex(FlexParams::new(0.0, 0.0, 0.0));
        if index < 2 {
            let badge = PriorityBadge::new(if index == 0 { Priority::Critical } else { Priority::Warning });
            ui::message_band(
                tree,
                bands,
                style,
                (widget(if index == 0 { badge.on_solid() } else { badge }).with_flex(FlexParams::new(0.0, 0.0, 0.0)), label, stamp, action),
            );
        } else {
            ui::message_band(tree, bands, style, (label, stamp, action));
        }
    }
}
