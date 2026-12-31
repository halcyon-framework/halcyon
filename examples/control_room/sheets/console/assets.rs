//! The selected equipment owns its header, alarm and measured readouts.

use super::{super::super::model::PointId, Actions, Command, DialogKind, Fields, Group, Shared, Ui, ui};
use halcyon::{
    core::composition::{flex, mount as install, widget},
    engines::cell_source::Severity,
    widgets::{
        button::Button,
        label::{Label, LabelColorRole},
        readout::StatusBadge,
        text_field::TextField,
    },
};
use std::{cell::Cell, rc::Rc};

pub(super) fn mount(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
) {
    use super::super::super::compose;
    use halcyon::{
        core::layout::{Alignment, EdgeInsets, FlexParams, Justification},
        widgets::flex::{Flex, SurfaceEdge, SurfaceRole},
    };
    let frame = compose::surface(tree, parent, FlexParams::new(888.0, 1.0, 888.0), SurfaceRole::WorkingSurface, Some(SurfaceEdge::Right));
    ui::header(tree, frame, "Master–detail", "");
    let split = compose::flow(tree, frame, Flex::row().with_align_items(Alignment::Stretch), FlexParams::new(1.0, 1.0, 1.0));
    let master = compose::surface(tree, split, FlexParams::new(249.0, 1.0, 249.0), SurfaceRole::DataWell, Some(SurfaceEdge::Right));
    let sender = actions.clone();
    let mut search = TextField::new()
        .with_placeholder("Find asset")
        .with_leading_icon(halcyon::core::icon::IconId::SEARCH);
    search.set_on_change(move |text| sender(Command::AssetSearch(text.to_owned())));
    let search_row = compose::padded(tree, master, FlexParams::fixed(42.0), compose::inset(12.0, 8.0), 0.0);
    compose::put(tree, search_row, search, FlexParams::fixed(26.0));
    super::super::super::master::mount_rows(tree, master, shared, actions, ui);

    let detail = compose::scroll(
        tree,
        split,
        FlexParams::new(639.0, 1.0, 639.0),
        halcyon::core::math::Size::zero(),
        Flex::column().with_align_items(Alignment::Stretch),
    );
    let parent = compose::flow(
        tree,
        detail,
        Flex::column()
            .with_align_items(Alignment::Stretch)
            .with_justify_content(Justification::Center)
            .with_padding(compose::inset(12.0, 0.0)),
        FlexParams::fixed(44.0),
    );
    let ((tag, description, state), (trend, stop)) = install(
        tree,
        parent,
        flex(
            Flex::row()
                .with_wrap()
                .with_spacing(0.0)
                .with_align_items(Alignment::Center)
                .with_justify_content(Justification::End),
            (
                flex(
                    Flex::row().with_spacing(8.0).with_align_items(Alignment::Center).with_padding(EdgeInsets {
                        left:   0.0,
                        right:  8.0,
                        top:    0.0,
                        bottom: 0.0,
                    }),
                    (
                        widget(Label::new("")).with_flex(FlexParams::new(0.0, 0.0, 0.0)).capture(),
                        widget(Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary))
                            .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                            .capture(),
                        widget(StatusBadge::new("RUNNING").with_severity(Severity::Success))
                            .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                            .capture(),
                    ),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 0.0)),
                flex(
                    Flex::row().with_spacing(8.0).with_align_items(Alignment::Center),
                    (
                        widget(Button::with_text("Open trend").on_click(super::super::super::commands::click(actions, Command::ShowTrends)))
                            .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                            .capture(),
                        widget(
                            Button::with_text("Stop")
                                .with_tone(halcyon::core::appearance::ButtonTone::Destructive)
                                .on_click(super::super::super::commands::click(actions, Command::Dialog(DialogKind::Stop))),
                        )
                        .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                        .capture(),
                    ),
                )
                .with_flex(FlexParams::new(0.0, 0.0, 0.0)),
            ),
        ),
    )
    .expect("ordinary selected equipment heading");
    ui.dynamic(tag, |model| model.assets[model.selected_asset].tag.into());
    ui.dynamic(description, |model| {
        let asset = &model.assets[model.selected_asset];
        format!("{} · {}", asset.title, asset.train)
    });
    ui.projections.push(Box::new(move |tree, model| {
        let running = model.assets[model.selected_asset].running;
        tree.update_widget(&state, |badge, effects| {
            let text = if running { "RUNNING" } else { "STOPPED" };
            if badge.text() != text {
                badge.set_text(text);
                badge.set_severity(if running { Severity::Success } else { Severity::Neutral });
                effects.invalidate_layout();
                effects.invalidate_paint();
            }
        })
        .expect("selected equipment state");
        tree.request_widget_enabled_handle(&stop, running).expect("asset stop availability");
        tree.request_widget_enabled_handle(&trend, true).expect("asset trend availability");
    }));

    use halcyon::widgets::{
        flex::MessageBandStyle,
        readout::{Priority, PriorityBadge, ValueReadout},
        retained_slot::RetainedSlot,
    };
    let alarm_visible = Rc::new(Cell::new(shared.lock().expect("initial alarm").asset_alarm().is_some()));
    let read = alarm_visible.clone();
    let alarm = compose::put(tree, detail, RetainedSlot::new().with_visibility(move || read.get()), FlexParams::fixed(34.0));
    let parent = tree.resolve_widget(&alarm).expect("retained alarm slot");
    let (_, message, reading, ack) = ui::mount_message_band(
        tree,
        parent,
        MessageBandStyle::Warning,
        (
            widget(PriorityBadge::new(Priority::Warning)).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
            widget(Label::new("").with_size(12.0).with_feedback_ink(MessageBandStyle::Warning.foreground()))
                .with_flex(FlexParams::new(0.0, 1.0, 0.0))
                .capture(),
            widget(Label::new("").with_size(12.0).with_feedback_ink(MessageBandStyle::Warning.foreground()))
                .with_flex(FlexParams::new(1.0, 0.0, 0.0))
                .capture(),
            widget(Button::with_text("Acknowledge").on_click(super::super::super::commands::click(actions, Command::Acknowledge)))
                .with_flex(FlexParams::new(0.0, 0.0, 0.0))
                .capture(),
        ),
    );
    ui.projections.push(Box::new(move |tree, model| {
        let condition = model.asset_alarm();
        let (caption, value) = condition.map_or_else(
            || (String::new(), String::new()),
            |point| {
                (
                    "Bearing temperature high ·".into(),
                    format!("{} · {:.1} °C  H{:.0}{}", point.tag, point.value, point.high, if point.acknowledged { " · ACK" } else { "" }),
                )
            },
        );
        tree.set_label_text(&message, caption).expect("live alarm caption");
        tree.set_label_text(&reading, value).expect("live alarm reading");
        if alarm_visible.replace(condition.is_some()) != condition.is_some() {
            tree.update_widget(&alarm, |_, effects| effects.invalidate_layout()).expect("alarm presence");
        }
        tree.request_widget_enabled_handle(&ack, condition.is_some_and(|point| !point.acknowledged))
            .expect("alarm acknowledgement availability");
    }));

    let mut headlines = Vec::new();
    let mut rows = Vec::new();
    let summary = compose::surface(tree, detail, FlexParams::fixed(59.0), SurfaceRole::DataWell, None);
    let summary = compose::flow(tree, summary, Flex::row().with_align_items(Alignment::Stretch), FlexParams::new(1.0, 1.0, 1.0));
    for (caption, unit) in [("SPEED", "rpm"), ("DISCHARGE", "bar"), ("FLOW", "m³/h"), ("SURGE MARGIN", "%")] {
        let cell = compose::padded(tree, summary, FlexParams::new(1.0, 1.0, 1.0), compose::inset(10.0, 2.0), 1.0);
        compose::put(tree, cell, Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::fixed(18.0));
        let metric = compose::put(tree, cell, halcyon::widgets::readout::ValueReadout::new("", unit).expect("summary text"), FlexParams::fixed(34.0));
        headlines.push((metric, unit));
    }

    let readouts = compose::flow(tree, detail, Flex::row().with_align_items(Alignment::Stretch), FlexParams::fixed(195.0));

    for (column, title, labels) in [
        (
            0,
            "OPERATING POINT",
            [
                "Suction pressure",
                "Suction temp.",
                "Discharge temp.",
                "Pressure ratio",
                "Shaft power",
                "Anti-surge valve",
                "Polytropic eff.",
            ],
        ),
        (
            1,
            "MACHINE",
            [
                "Type",
                "Run hours",
                "Starts",
                "Lube oil pressure",
                "Seal gas ΔP",
                "Next overhaul",
                "Serial number",
            ],
        ),
    ] {
        let group = compose::padded(tree, readouts, FlexParams::new(1.0, 1.0, 1.0), compose::inset(12.0, 3.0), 0.0);
        ui::rule(tree, group, title);
        for (row, label) in labels.into_iter().enumerate() {
            let unit = if column == 0 {
                ["bar", "°C", "°C", "", "MW", "%", "%"][row]
            } else {
                ["", "h", "", "bar", "bar", "", ""][row]
            };
            let handle = compose::put(
                tree,
                group,
                ValueReadout::new("", unit)
                    .expect("selected asset reading")
                    .with_row_caption(label)
                    .expect("selected asset key"),
                FlexParams::fixed(22.0),
            );
            rows.push((handle, column, row, unit));
        }
    }

    ui.projections.push(Box::new(move |tree, model| {
        let values = model.asset_readings();
        for (index, (handle, unit)) in headlines.iter().enumerate() {
            let value = match index {
                0 => format!("{:.0}", values[7]),
                1 => format!("{:.1}", values[1]),
                2 => format!("{:.0}", values[3]),
                _ => format!("{:.1}", 14.2 + model.selected_asset as f64 - 1.0),
            };
            tree.update_widget(handle, |reading, effects| {
                if reading.set_content(value, *unit).expect("headline reading") {
                    effects.invalidate_paint();
                }
            })
            .expect("selected asset headline");
        }
        for (handle, column, row, unit) in &rows {
            let value = if *column == 0 {
                match row {
                    0 => format!("{:.2}", values[0]),
                    1 => format!("{:.1}", 31.6 + model.selected_asset as f64 - 1.0),
                    2 => format!(
                        "{:.1}",
                        if model.selected_asset == 1 {
                            model.point(PointId(5)).map_or(112.4, |point| point.value)
                        } else {
                            107.0 + model.selected_asset as f64
                        }
                    ),
                    3 => format!("{:.2}", values[2]),
                    4 => format!("{:.2}", values[5]),
                    5 => "0.0".into(),
                    _ => format!("{:.1}", values[6]),
                }
            } else {
                match row {
                    0 => format!("GT-{}", model.assets[model.selected_asset].tag.trim_start_matches("K-")),
                    1 => format!("{}", 18420 + model.selected_asset as u64 * 70 - 70),
                    2 => format!("{}", 211 + model.selected_asset),
                    3 => format!("{:.2}", values[12]),
                    4 => format!("{:.2}", values[13]),
                    5 => "2027-04".into(),
                    _ => format!("K21-{:06}", 4416 + model.selected_asset),
                }
            };
            tree.update_widget(handle, |reading, effects| {
                if reading.set_content(value, *unit).expect("selected asset row content") {
                    effects.invalidate_paint();
                }
            })
            .expect("selected asset row");
        }
    }));

    let sharing = compose::padded(tree, detail, FlexParams::fixed(24.0), compose::inset(12.0, 0.0), 0.0);
    ui::rule(tree, sharing, "LOAD SHARING");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Console,
    };
    {
        let mut rows = ui::FormRows::new(tree, detail, &["Strategy", "Bias"]);
        rows.segments(&mut fields, "Strategy", "console.strategy", &["Equal margin", "Equal flow", "Fixed"], 0);
        rows.slider(&mut fields, "Bias", "console.bias", 5.0, -100.0, 100.0, 1, "%");
    }
    {
        use halcyon::{
            core::composition::flex,
            widgets::{flex::Flex, form_row::FormCaptionStyle},
        };
        let parent = compose::padded(tree, detail, FlexParams::fixed(32.0), compose::inset(12.0, 0.0), 0.0);
        let (first, second, third) = install(
            tree,
            parent,
            flex(
                Flex::row().with_spacing(12.0),
                (
                    widget(Flex::column().with_align_items(halcyon::core::layout::Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(halcyon::core::layout::Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                    widget(Flex::column().with_align_items(halcyon::core::layout::Alignment::Stretch))
                        .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                        .capture(),
                ),
            ),
        )
        .expect("equal load-sharing fields");
        for (handle, caption, key, initial, unit, decimals) in [
            (first, "Max step", "console.step", 25.0, "rpm/min", 0),
            (second, "Hold-off", "console.hold", 60.0, "s", 0),
            (third, "Deadband", "console.deadband", 0.8, "%", 1),
        ] {
            let parent = tree.resolve_widget(&handle).expect("load-sharing column");
            let mut rows = ui::FormRows::styled(tree, parent, &[caption], FormCaptionStyle::default(), 0.0);
            rows.number(&mut fields, caption, key, initial, 0.0, 600.0, decimals, "", unit);
        }
    }
    {
        use halcyon::{core::layout::Alignment, widgets::flex::Flex};
        let parent = compose::padded(tree, detail, FlexParams::fixed(26.0), compose::inset(12.0, 0.0), 0.0);
        let flow = install(tree, parent, widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture()).expect("load-sharing checks");
        let flow = tree.resolve_widget(&flow).expect("checks body");
        fields.check_in(tree, flow, "console.include", "Include in performance controller", true);
        fields.check_in(tree, flow, "console.unload", "Allow automatic unload", false);
    }
}
