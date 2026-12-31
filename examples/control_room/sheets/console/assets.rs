//! The selected equipment owns its header, alarm and measured readouts.

use super::{super::super::model::PointId, Actions, Command, DialogKind, Fields, Fit, GridBuilder, Group, Shared, Surface, Ui, rect, ui};
use halcyon::{
    core::composition::{mount as install, widget},
    engines::cell_source::Severity,
    widgets::{
        button::Button,
        label::{Label, LabelColorRole},
        readout::StatusBadge,
        text_field::TextField,
    },
};
use std::{cell::Cell, rc::Rc};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    ui::header(grid, 0.0, 888.0, "Master–detail", "");
    let mut master = super::super::pane(grid, rect(0.0, 30.0, 249.0, 522.0), Surface::Well);
    let sender = actions.clone();
    let mut search = TextField::new()
        .with_placeholder("Find asset")
        .with_leading_icon(halcyon::core::icon::IconId::SEARCH);
    search.set_on_change(move |text| sender(Command::AssetSearch(text.to_owned())));
    master.add(rect(12.0, 8.0, 225.0, 26.0), Fit::Control, search);
    super::super::super::master::mount_rows(&mut master, shared, actions, ui);
    master.finish();

    let mut detail = super::super::pane(grid, rect(249.0, 30.0, 639.0, 522.0), Surface::Pane);
    use halcyon::{
        core::{
            composition::flex,
            layout::{Alignment, EdgeInsets, FlexParams, Justification},
        },
        widgets::flex::Flex,
    };
    let parent = detail.reserve(rect(12.0, 0.0, 615.0, 44.0), Fit::FixedHeight);
    let ((tag, description, state), (trend, stop)) = install(
        detail.tree,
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
                            .with_flex(FlexParams::new(1.0, 1.0, 0.0))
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
    let alarm = detail.add(rect(0.0, 46.0, 639.0, 34.0), Fit::Fill, RetainedSlot::new().with_visibility(move || read.get()));
    let parent = detail.tree.resolve_widget(&alarm).expect("retained alarm slot");
    let (_, message, reading, ack) = ui::mount_message_band(
        detail.tree,
        parent,
        MessageBandStyle::Warning,
        (
            widget(PriorityBadge::new(Priority::Warning)).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
            widget(Label::new("").with_size(12.0).with_feedback_ink(MessageBandStyle::Warning.foreground()))
                .with_flex(FlexParams::new(1.0, 1.0, 1.0))
                .capture(),
            widget(Label::new("").with_size(12.0).with_feedback_ink(MessageBandStyle::Warning.foreground()))
                .with_flex(FlexParams::new(0.0, 0.0, 0.0))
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
    let mut summary = super::super::pane(&mut detail, rect(12.0, 80.0, 615.0, 59.0), Surface::Well);
    for (index, (caption, unit)) in [("SPEED", "rpm"), ("DISCHARGE", "bar"), ("FLOW", "m³/h"), ("SURGE MARGIN", "%")]
        .into_iter()
        .enumerate()
    {
        let x = index as f32 * 153.75;
        ui::muted(&mut summary, rect(x + 10.0, 2.0, 140.0, 18.0), caption);
        let metric = summary.add(rect(x + 10.0, 21.0, 140.0, 34.0), Fit::Fill, halcyon::widgets::readout::ValueReadout::new("", unit).expect("summary text"));
        headlines.push((metric, unit));
        if index > 0 {
            summary.seam(x, 8.0, 1.0, 43.0);
        }
    }

    summary.finish();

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
        let mut group = super::super::pane(&mut detail, rect(column as f32 * 319.5, 139.0, 319.5, 195.0), Surface::None);
        ui::rule(&mut group, 6.0, 319.5, title);
        for (row, label) in labels.into_iter().enumerate() {
            let y = 30.0 + row as f32 * 22.0;
            let unit = if column == 0 {
                ["bar", "°C", "°C", "", "MW", "%", "%"][row]
            } else {
                ["", "h", "", "bar", "bar", "", ""][row]
            };
            let handle = group.add(
                rect(12.0, y, 295.5, 22.0),
                Fit::Fill,
                ValueReadout::new("", unit)
                    .expect("selected asset reading")
                    .with_row_caption(label)
                    .expect("selected asset key"),
            );
            rows.push((handle, column, row, unit));
        }

        group.finish();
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

    ui::rule(&mut detail, 334.0, 639.0, "LOAD SHARING");
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Console,
    };
    {
        let mut rows = ui::FormRows::in_pane(&mut detail, rect(0.0, 355.0, 639.0, 64.0), &["Strategy", "Bias"]);
        rows.segments(&mut fields, "Strategy", "console.strategy", &["Equal margin", "Equal flow", "Fixed"], 0);
        rows.slider(&mut fields, "Bias", "console.bias", 5.0, -100.0, 100.0, 1, "%");
    }
    {
        use halcyon::{
            core::composition::flex,
            widgets::{flex::Flex, form_row::FormCaptionStyle},
        };
        let parent = detail.reserve(rect(12.0, 419.0, 615.0, 32.0), Fit::FixedHeight);
        let (first, second, third) = install(
            detail.tree,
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
            let parent = detail.tree.resolve_widget(&handle).expect("load-sharing column");
            let mut rows = ui::FormRows::styled(detail.tree, parent, &[caption], FormCaptionStyle::default(), 0.0);
            rows.number(&mut fields, caption, key, initial, 0.0, 600.0, decimals, "", unit);
        }
    }
    {
        use halcyon::{core::layout::Alignment, widgets::flex::Flex};
        let parent = detail.reserve(rect(12.0, 458.0, 615.0, 26.0), Fit::Control);
        let flow =
            install(detail.tree, parent, widget(Flex::row().with_spacing(8.0).with_align_items(Alignment::Center)).capture()).expect("load-sharing checks");
        let flow = detail.tree.resolve_widget(&flow).expect("checks body");
        fields.check_in(detail.tree, flow, "console.include", "Include in performance controller", true);
        fields.check_in(detail.tree, flow, "console.unload", "Allow automatic unload", false);
    }
    detail.finish();
}
