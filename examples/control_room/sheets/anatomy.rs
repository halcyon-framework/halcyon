//! Live controls beside explicit, noninteractive comparative state specimens.

mod cells;

use super::{
    super::{
        commands::{Actions, Command, DialogKind, click},
        layout::{Fit, GridBuilder, Surface},
        model::{FieldKey, Group, Shared, Value},
        specimens::{Kind, Specimen},
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::{
    core::{appearance::ButtonTone, theme::ControlChromeState},
    model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem},
    widgets::{button::Button, dropdown_menu::DropdownMenu, progress_bar::ProgressBar},
};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    controls(grid, shared, actions, ui);
    cells::mount(grid, shared, actions, ui);
    variants(grid, shared, actions, ui);
    menus(grid, shared, actions, ui);
    signals(grid, actions, ui);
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
                        (super::super::icons::CommandIcon::Refresh, "Reset sample controls", Command::Revert(Group::Anatomy)),
                        (super::super::icons::CommandIcon::Filter, "Filter alarm points", Command::PointFilter(super::super::model::Filter::Alarms)),
                        (super::super::icons::CommandIcon::Pause, "Pause live update", Command::Pause),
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
                    fields.text(&mut pane, bounds, "anatomy.search", text, false);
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
                    use halcyon::{
                        model::tab_bar::tab_bar_sink,
                        widgets::tab_bar::{TabBar, TabId},
                    };
                    let key = FieldKey("anatomy.tabs");
                    shared
                        .lock()
                        .expect("anatomy tabs")
                        .register(key, Group::Anatomy, Value::Choice(0), super::super::model::Rule::Choice(2));
                    let sink = tab_bar_sink();
                    let mut bar = TabBar::new(sink.clone());
                    bar.set_tabs(&[(TabId(1), "Trends", true), (TabId(2), "Log", true)]);
                    bar.set_active_tab(Some(TabId(1)));
                    let handle = pane.add(bounds, Fit::Fill, bar);
                    let sender = actions.clone();
                    fields.ui.projections.push(Box::new(move |tree, model| {
                        if let Some(tab) = sink.take() {
                            sender(Command::Value(key, Value::Choice(usize::from(tab == TabId(2)))));
                        }

                        tree.update_widget(&handle, |bar, effects| {
                            bar.set_active_tab(Some(TabId(model.fields[&key].value.choice() as u32 + 1)));
                            effects.invalidate_paint();
                        })
                        .expect("ordinary live tab specimen");
                    }));
                }

                Kind::List => {
                    ui::button(&mut pane, bounds, "Feed line B", actions, Command::SelectAsset(1));
                    pane.add(
                        rect(bounds.x + 3.0, y + 6.0, 14.0, 14.0),
                        Fit::Fill,
                        super::super::signals::Symbol::new(halcyon::core::icon::IconId::CHEVRON_RIGHT),
                    );
                }

                Kind::Section => {
                    use halcyon::core::{
                        composition::{button, mount, widget},
                        icon::IconId,
                    };
                    let key = FieldKey("anatomy.limits");
                    shared
                        .lock()
                        .expect("disclosure state")
                        .register(key, Group::Anatomy, Value::Flag(true), super::super::model::Rule::Flag);
                    let sender = actions.clone();
                    let model = shared.clone();
                    let host = pane.reserve(bounds, Fit::Fill);
                    let content = mount(
                        pane.tree,
                        host,
                        button(widget(super::super::layout::Grid::new(150.0, 26.0, Surface::Band)).capture()).on_click(move || {
                            let expanded = model.lock().expect("disclosure command").fields[&key].value.flag();
                            sender(Command::Value(key, Value::Flag(!expanded)));
                        }),
                    )
                    .expect("ordinary limits disclosure Button");
                    let node = pane.tree.resolve_widget(&content).expect("limits caption identity");
                    let handle = pane
                        .tree
                        .widget_handle::<Button>(pane.tree.parent(node).expect("limits Button owner"))
                        .expect("limits Button");
                    pane.tree
                        .update_widget(&handle, |button, effects| {
                            button.padding = Some(halcyon::core::layout::Padding::all(0.0));
                            button.set_toolbar_chrome(halcyon::core::appearance::ToolbarButtonTone::Neutral, None);
                            effects.invalidate_layout();
                        })
                        .expect("limits Button allocation");
                    let mut content = GridBuilder::from_handle(pane.tree, content);
                    let arrow = content.add(rect(2.0, 6.0, 14.0, 14.0), Fit::Fill, super::super::signals::Symbol::new(IconId::CHEVRON_DOWN));
                    content.add(rect(22.0, 4.0, 128.0, 18.0), Fit::Fill, halcyon::widgets::section_header::SectionHeader::new("LIMITS"));
                    content.finish();
                    fields.ui.projections.push(Box::new(move |tree, model| {
                        let icon = if model.fields[&key].value.flag() { IconId::CHEVRON_DOWN } else { IconId::CHEVRON_RIGHT };
                        tree.update_widget(&arrow, |arrow, effects| {
                            if arrow.icon != icon {
                                arrow.icon = icon;
                                effects.invalidate_paint();
                            }
                        })
                        .expect("live limits disclosure");
                    }));
                }
            }
            pane.finish();
        }

        for (index, state) in [
            ControlChromeState::Hovered,
            ControlChromeState::Focused,
            ControlChromeState::Pressed,
            ControlChromeState::Disabled,
        ]
        .into_iter()
        .enumerate()
        {
            let handle = pane.add(rect(350.0 + index as f32 * 183.5, y, width, 26.0), Fit::Compact, Specimen::new(kind, state, text));
            if matches!(kind, Kind::Text | Kind::Number | Kind::Slider | Kind::Dropdown) {
                let key = FieldKey(match kind {
                    Kind::Text => "anatomy.tag",
                    Kind::Number => "anatomy.speed",
                    Kind::Dropdown => "anatomy.mode",
                    _ => "anatomy.slider",
                });
                fields.ui.projections.push(Box::new(move |tree, model| {
                    tree.update_widget(&handle, |sample, effects| {
                        sample.text = if matches!(kind, Kind::Slider) {
                            format!("{:.0}%", model.fields[&key].value.number())
                        } else if matches!(kind, Kind::Dropdown) {
                            ["Manual", "Auto", "Cascade"][model.fields[&key].value.choice()].into()
                        } else {
                            model.fields[&key].raw.clone()
                        };
                        if let Value::Number(value) = model.fields[&key].value {
                            sample.value = (value / 100.0) as f32;
                        }

                        effects.invalidate_paint();
                    })
                    .expect("comparative state values");
                }));
            }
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
            variants.add(
                rect(132.0 + column as f32 * 98.0, y, 92.0, 26.0),
                Fit::Control,
                Button::with_text(*text).with_inline_chrome().on_click(click(
                    actions,
                    match (index, column) {
                        (0, 0) => Command::Revert(Group::Anatomy),
                        (0, 1) => Command::Dialog(DialogKind::Setpoint),
                        (0, _) => Command::UndoDraft,
                        (1, 0) => Command::Pause,
                        (1, 1) => Command::Value(FieldKey("workbench.tab"), Value::Choice(2)),
                        (1, _) => Command::Value(FieldKey("workbench.tab"), Value::Choice(1)),
                        _ => Command::AcknowledgeAll,
                    },
                )),
            );
        }
    }

    ui::caption(&mut variants, rect(12.0, 113.0, 114.0, 26.0), "Split button");
    let (handle, sink) = dropdown_menu_handle();
    let mut acknowledge = DropdownMenu::new(handle, "Acknowledge all");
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
    variants.add(rect(132.0, 113.0, 296.0, 26.0), Fit::Control, acknowledge);
    ui.menus.push((sink, vec![Command::AcknowledgeAll, Command::Shelve]));

    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    ui::caption(&mut variants, rect(12.0, 151.0, 114.0, 26.0), "Mixed check");
    fields.check(&mut variants, rect(132.0, 151.0, 150.0, 26.0), "variant.trains", "All trains", true);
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
    let mut frame = pane(grid, rect(1100.0, 0.0, 820.0, 267.0), Surface::Pane);
    ui::header(&mut frame, 0.0, 820.0, "Menus and tooltips", "");
    let mut pane = frame.scrolling(rect(0.0, 30.0, 820.0, 237.0), 820.0, Surface::Pane).with_offset(0.0, -30.0);
    pane.fixed_rows();
    let mut column = pane.rigid(rect(1.0, 42.0, 252.0, 225.0), Surface::None).with_offset(-1.0, -42.0);
    use halcyon::{model::selection_resolver::OptionId, widgets::combo_box::ChoiceMenuRow};
    let rows = [
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(0),
            label:    "Flow control",
            trailing: Some("FIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(1),
            label:    "Pressure control",
            trailing: Some("PIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(2),
            label:    "Level control",
            trailing: Some("LIC"),
        },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(3),
            label:    "Temperature control",
            trailing: Some("TIC"),
        },
        ChoiceMenuRow::Separator,
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(4),
            label:    "Ratio control",
            trailing: None,
        },
        ChoiceMenuRow::Unavailable { label: "Override" },
        ChoiceMenuRow::Item {
            id:       OptionId::from_raw(5),
            label:    "Manual output",
            trailing: None,
        },
    ];
    let control = Fields {
        shared,
        actions,
        ui,
        group: Group::Session,
    }
    .menu_choice(&mut column, rect(13.0, 42.0, 230.0, 26.0), "menu.control", &rows, OptionId::from_raw(1));
    let mut specimen = ui.menu_specimen(&mut column, rect(1.0, 59.0, 252.0, 208.0), move |tree| {
        tree.read_widget(&control, |combo| combo.is_popup_visible()).expect("current control menu")
    });
    specimen.add(rect(1.0, 59.0, 252.0, 208.0), Fit::Fill, super::super::signals::MenuShadow::new(12.0, 10.0));
    let mut menu = super::pane(&mut specimen, rect(13.0, 71.0, 230.0, 182.0), Surface::Menu);
    menu.frame();
    let mut y = 4.0;
    for row in rows {
        let (id, text, trailing) = match row {
            ChoiceMenuRow::Item { id, label, trailing } => (Some(id), label, trailing),
            ChoiceMenuRow::Unavailable { label } => (None, label, None),
            ChoiceMenuRow::Separator => {
                menu.seam(8.0, y + 3.0, 214.0, 1.0);
                y += 6.0;
                continue;
            }
        };
        let mut value = Button::with_text(text)
            .with_caption_alignment(halcyon::core::paragraph::TextAlign::Left)
            .with_inline_chrome()
            .with_enabled(id.is_some());
        if let Some(id) = id {
            value = value.on_click(click(actions, Command::Value(FieldKey("menu.control"), Value::Choice(id.raw() as usize))));
        }
        let button = menu.add(rect(23.0, y, 203.0, 24.0), Fit::Fill, value);
        let mark = menu.add(rect(5.0, y + 5.0, 14.0, 14.0), Fit::Fill, super::super::signals::Symbol::new(halcyon::core::icon::IconId::CHECK));
        ui.projections.push(Box::new(move |tree, model| {
            let selected = id.is_some_and(|id| model.fields[&FieldKey("menu.control")].value.choice() == id.raw() as usize);
            tree.update_widget(&mark, |mark, effects| {
                if mark.shown != selected {
                    mark.shown = selected;
                    effects.invalidate_paint();
                }
            })
            .expect("menu selection check");
            tree.update_widget(&button, |button, effects| {
                if button.set_toolbar_chrome(
                    halcyon::core::appearance::ToolbarButtonTone::Neutral,
                    Some(halcyon::core::appearance::ProductSelectionFact {
                        owner: halcyon::core::appearance::ProductAppearanceOwner(0x43524d),
                        selected,
                    }),
                ) {
                    effects.invalidate_paint();
                }
            })
            .expect("menu specimen current choice");
        }));
        if let Some(detail) = trailing {
            menu.add(rect(185.0, y, 38.0, 24.0), Fit::Fill, super::super::presentation::EndLabel::new(detail));
        }
        y += 24.0;
    }
    menu.finish();
    specimen.finish();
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
    trigger.set_actions(
        commands
            .iter()
            .enumerate()
            .map(|(index, (label, _))| MenuItem::ActionRow {
                id:       index as u32 + 1,
                label:    (*label).into(),
                icon:     None,
                shortcut: (!SHORTCUTS[index].is_empty()).then(|| SHORTCUTS[index].into()),
                disabled: index == 5,
                submenu:  None,
            })
            .collect(),
    );
    column.add(rect(263.0, 42.0, 220.0, 26.0), Fit::Control, trigger);
    ui.menus.push((sink, commands.iter().map(|(_, command)| command.clone()).collect()));
    let mut specimen = ui.menu_specimen(&mut column, rect(253.0, 59.0, 242.0, 208.0), move |_| controller.borrow().is_open());
    specimen.add(rect(253.0, 59.0, 242.0, 208.0), Fit::Fill, super::super::signals::MenuShadow::new(10.0, 12.0));
    let mut context = super::pane(&mut specimen, rect(263.0, 71.0, 220.0, 182.0), Surface::Menu);
    context.frame();
    for (index, (text, command)) in commands.into_iter().enumerate() {
        let y = 3.0 + index as f32 * 26.0 + if index >= 2 { 5.0 } else { 0.0 } + if index >= 4 { 5.0 } else { 0.0 };
        context.add(
            rect(4.0, y, 212.0, 26.0),
            Fit::Fill,
            Button::with_text(text)
                .with_caption_alignment(halcyon::core::paragraph::TextAlign::Left)
                .with_inline_chrome()
                .with_enabled(index != 5)
                .on_click(click(actions, command)),
        );
        context.add(rect(143.0, y, 73.0, 26.0), Fit::Fill, super::super::presentation::EndLabel::new(SHORTCUTS[index]));
    }

    context.seam(8.0, 56.0, 204.0, 1.0);
    context.seam(8.0, 113.0, 204.0, 1.0);
    context.finish();
    specimen.finish();
    column.finish();
    let mut tooltip = pane.rigid(rect(503.0, 42.0, 305.0, 143.0), Surface::Well);
    tooltip.frame();
    for (index, text) in ["PIC-2041", "Discharge header pressure"].iter().enumerate() {
        if index == 0 {
            ui::label(&mut tooltip, rect(10.0, 7.0, 285.0, 24.0), *text);
        } else {
            ui::muted(&mut tooltip, rect(10.0, 7.0 + index as f32 * 25.0, 285.0, 24.0), *text);
        }
    }

    for (index, (label, value)) in [("Range", "0–16 bar"), ("High limit", "12.50 bar"), ("Updated", "12:54:08")]
        .into_iter()
        .enumerate()
    {
        let y = 57.0 + index as f32 * 25.0;
        ui::muted(&mut tooltip, rect(10.0, y, 125.0, 24.0), label);
        tooltip.add(rect(140.0, y, 155.0, 24.0), Fit::Fill, super::super::presentation::EndLabel::new(value));
    }

    tooltip.finish();
    ui::icon_button(&mut pane, rect(503.0, 190.0, 26.0, 26.0), super::super::icons::CommandIcon::Pause, "Pause live update", actions, Command::Pause);
    let mut tooltip = pane.rigid(rect(503.0, 220.0, 190.0, 27.0), Surface::Well);
    tooltip.frame();
    ui::muted(&mut tooltip, rect(8.0, 0.0, 174.0, 27.0), "Pause live update");
    tooltip.finish();
    let choice = ui::muted(&mut pane, rect(699.0, 220.0, 109.0, 27.0), "");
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

fn signals(grid: &mut GridBuilder<'_>, actions: &Actions, ui: &mut Ui) {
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
        pane.add(rect(160.0 + index as f32 * 160.0, 43.0, 24.0, 26.0), Fit::Center, super::super::signals::PriorityMark::new(index as u8 + 1));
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
        mount(pane.tree, inline, widget(super::super::signals::InlineStatus::new(severity, outline)).with_flex(FlexParams::fixed(8.0)))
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
        let surface = match severity {
            Severity::Error => Surface::CriticalSolid,
            Severity::Warning => Surface::Warning,
            _ => Surface::Pane,
        };
        let mut banner = super::pane(&mut pane, rect(13.0, 160.0 + index as f32 * 40.0, 795.0, 32.0), surface);
        banner.signal(severity);
        if index < 2 {
            let mark = super::super::signals::PriorityMark::new(index as u8 + 1);
            banner.add(rect(10.0, 5.0, 22.0, 22.0), Fit::Fill, if index == 0 { mark.on_solid() } else { mark });
        }

        let label = Label::new(text);
        let timestamp = Label::new(["12:54:08", "12:53:40", "12:53:28"][index]).with_size(12.0);
        let label =
            banner.add(rect(42.0, 0.0, 551.0, 32.0), Fit::Center, if index == 0 { label.with_color(halcyon::core::paint::Color::WHITE) } else { label });
        let timestamp = banner.add(
            rect(594.0, 0.0, 76.0, 32.0),
            Fit::Center,
            if index == 0 {
                timestamp.with_color(halcyon::core::paint::Color::WHITE)
            } else {
                timestamp.with_color_role(halcyon::widgets::label::LabelColorRole::Secondary)
            },
        );
        if index == 1 {
            super::super::presentation::line_tone(ui, label, |_| super::super::presentation::Tone::Warning);
            super::super::presentation::line_tone(ui, timestamp, |_| super::super::presentation::Tone::Warning);
        }

        ui::button(&mut banner, rect(677.0, 3.0, 106.0, 26.0), if index == 1 { "Acknowledge" } else { "Details" }, actions, command);
        banner.finish();
    }

    pane.finish();
}
