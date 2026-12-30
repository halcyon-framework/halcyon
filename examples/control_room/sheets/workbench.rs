//! Retained workbench pages: real traced equipment, editable alarms and live history.

mod equipment;

use super::super::{
    commands::{Actions, Command, click},
    layout::{Fit, GridBuilder, Surface},
    model::{FieldKey, Group, Shared},
    ui::{self, Fields, Ui, rect},
};
use halcyon::{
    core::{
        composition::{build, list_view, mount as install, toolbar_group, widget},
        layout::FlexParams,
    },
    widgets::{button::Button, text_field::TextField},
};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let mut pane = super::pane(grid, rect(1100.0, 552.0, 820.0, 464.0), Surface::Pane);
    ui::header(&mut pane, 0.0, 820.0, "Toolbar, tabs, tree and list", "");
    let commands = [
        ("New", Command::AddPoint(false)),
        ("Duplicate", Command::AddPoint(true)),
        ("Delete", Command::RemovePoint),
        ("Table", Command::Value(FieldKey("workbench.tab"), super::super::model::Value::Choice(1))),
        ("Plot", Command::Value(FieldKey("workbench.tab"), super::super::model::Value::Choice(2))),
        ("Filter alarms", Command::PointFilter(super::super::model::Filter::Alarms)),
    ];
    let sender = actions.clone();
    let search_key = FieldKey("workbench.search");
    shared.lock().expect("equipment query").register(
        search_key,
        Group::Session,
        super::super::model::Value::Text(String::new()),
        super::super::model::Rule::Text { required: false },
    );
    let search_actions = actions.clone();
    let mut search = TextField::new()
        .with_placeholder("Find equipment")
        .with_text(&shared.lock().expect("equipment query").fields[&search_key].raw);
    search.set_on_change(move |text| search_actions(Command::Text(search_key, text.into())));
    ui::toolbar(
        &mut pane,
        rect(0.0, 30.0, 820.0, 36.0),
        build(move |toolbar| {
            toolbar.mount(toolbar_group(
                halcyon::widgets::toolbar::ToolbarGroup::new(),
                build(move |scope| {
                    for (caption, command) in commands {
                        scope.mount(widget(Button::with_text(caption).with_inline_chrome().on_click(click(&sender, command))))?;
                    }

                    Ok(())
                }),
            ))?;
            toolbar.mount(widget(search).with_flex(FlexParams::fixed(176.0)))?;
            Ok(())
        }),
    );
    Fields {
        shared,
        actions,
        ui,
        group: Group::Session,
    }
    .segments(&mut pane, rect(0.0, 66.0, 820.0, 28.0), "workbench.tab", &["Equipment", "Alarms", "Trends", "History"], 0);
    let pages = ui.tabs(&mut pane, rect(0.0, 94.0, 820.0, 370.0), FieldKey("workbench.tab"), 4);
    {
        let mut equipment = GridBuilder::new(pane.tree, pages[0], 820.0, 370.0, Surface::Pane);
        equipment::mount(&mut equipment, shared, actions, ui);
        super::super::data::mount_events(&mut equipment, rect(340.0, 0.0, 480.0, 370.0), shared);
        equipment.seam(340.0, 0.0, 1.0, 370.0);
        equipment.finish();
    }

    {
        let list = super::super::data::point_table(shared, actions, ui);
        install(pane.tree, pages[1], list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0))).expect("live alarm point table");
    }

    {
        let mut trends = GridBuilder::new(pane.tree, pages[2], 820.0, 370.0, Surface::Well);
        let samples: Vec<_> = shared.lock().expect("trend data").telemetry.samples.iter().copied().collect();
        for (channel, caption, threshold) in [(0, "Bearing temperature · °C", Some(85.0)), (1, "Discharge pressure · bar", None)] {
            let (low, high) = super::super::model::DISPLAY_DOMAINS[channel];
            ui::muted(&mut trends, rect(12.0, channel as f32 * 180.0, 796.0, 26.0), caption);
            let handle = trends.add(
                rect(12.0, 30.0 + channel as f32 * 180.0, 796.0, 135.0),
                Fit::Fill,
                super::super::charts::Trend::new(samples.clone(), channel, 1800.0, low, high, threshold),
            );
            ui.projections.push(Box::new(move |tree, model| {
                tree.update_widget(&handle, |chart, effects| {
                    chart.samples = model.telemetry.samples.iter().copied().collect();
                    chart.window = model.telemetry.window_seconds;
                    effects.invalidate_paint();
                })
                .expect("retained workbench trend");
            }));
        }

        trends.finish();
    }

    {
        let mut history = GridBuilder::new(pane.tree, pages[3], 820.0, 370.0, Surface::Well);
        super::super::data::mount_events(&mut history, rect(0.0, 0.0, 820.0, 370.0), shared);
        history.finish();
    }

    pane.finish();
}
