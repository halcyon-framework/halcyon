//! Retained workbench pages: real traced equipment, editable alarms and live history.

mod equipment;

use super::super::{
    commands::{Actions, Command, click},
    compose,
    model::{FieldKey, Group, Shared},
    ui::{self, Fields, Ui},
};
use halcyon::{
    core::{
        composition::{build, list_view, mount as install, toolbar_group, widget},
        layout::{Alignment, FlexParams},
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::{
        button::Button,
        flex::{Flex, SurfaceRole},
        text_field::TextField,
    },
};

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let pane = compose::surface(tree, parent, FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
    ui::header(tree, pane, "Toolbar, tabs, tree and list", "");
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
        .with_leading_icon(halcyon::core::icon::IconId::SEARCH)
        .with_text(&shared.lock().expect("equipment query").fields[&search_key].raw);
    search.set_on_change(move |text| search_actions(Command::Text(search_key, text.into())));
    ui::toolbar(
        tree,
        pane,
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
    let selected = Fields {
        shared,
        actions,
        ui,
        group: Group::Session,
    }
    .tabs(tree, pane, "workbench.tab", &["Equipment", "Alarms", "Trends", "History"], 0, Group::Session);
    let pages = ui.tabs(tree, pane, FieldKey("workbench.tab"), 4, selected);
    {
        let pair = compose::flow(tree, pages[0], Flex::row().with_align_items(Alignment::Stretch), FlexParams::new(1.0, 1.0, 1.0));
        let equipment = compose::column(tree, pair, FlexParams::new(340.0, 1.0, 340.0), 0.0);
        equipment::mount(tree, equipment, shared, actions, ui);
        let events = compose::column(tree, pair, FlexParams::new(480.0, 1.0, 480.0), 0.0);
        super::super::data::mount_events(tree, events, shared);
    }

    {
        let list = super::super::data::point_table(shared, actions, ui);
        let table =
            halcyon::core::composition::mount(tree, pages[1], list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0)).capture())
                .expect("live alarm point table");
        super::super::data::bind_point_table(ui, table);
    }

    {
        let trends = compose::scroll(
            tree,
            pages[2],
            FlexParams::new(1.0, 1.0, 1.0),
            halcyon::core::math::Size::zero(),
            Flex::column().with_spacing(12.0).with_align_items(Alignment::Stretch),
        );
        for (channel, caption) in [(0, "Bearing temperature · °C"), (1, "Discharge pressure · bar")] {
            let presentation = {
                let model = shared.lock().expect("trend data");
                super::super::charts::presentation(&model, channel, model.telemetry.window_seconds)
            };
            ui::muted(tree, trends, caption);
            let handle = compose::put(tree, trends, halcyon::widgets::sparkline::LineChart::new(presentation), FlexParams::fixed(135.0));
            super::super::charts::bind(ui, handle, channel, |model| model.telemetry_visible());
        }
    }

    {
        super::super::data::mount_events(tree, pages[3], shared);
    }
}
