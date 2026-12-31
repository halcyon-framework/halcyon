//! Aligned parameter rows, validation and linked real numeric/slider inputs.

use super::{
    super::{
        commands::{Actions, Command},
        layout::{Fit, GridBuilder, Surface},
        model::{Group, Shared},
        presentation::{self, Tone},
        ui::{self, Fields, Ui, rect},
    },
    pane,
};
use halcyon::{core::appearance::ButtonTone, widgets::range_slider::RangeSlider};

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    left(grid, shared, actions, ui);
    middle(grid, shared, actions, ui);
    right(grid, shared, actions, ui);
    grid.seam(560.0, 0.0, 1.0, 1016.0);
    grid.seam(1260.0, 0.0, 1.0, 1016.0);
}

fn left(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use halcyon::{
        core::{
            composition::widget,
            layout::{Alignment, FlexParams},
        },
        widgets::{
            button::Button,
            flex::Flex,
            form_row::{FormCaptionReserve, FormCaptionStyle},
            label::{Label, LabelColorRole},
        },
    };
    let mut pane = pane(grid, rect(0.0, 0.0, 560.0, 1016.0), Surface::Pane);
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(
        [
            "Loop tag",
            "Description",
            "Controller mode",
            "Action",
            "Setpoint",
            "Ramp",
            "Sample period",
            "Deadband",
            "Totalised volume",
            "Output limits",
            "Trim",
            "Valve output",
            "Kp",
            "Ti",
            "Filter constant",
            "Derivative",
            "Work order *",
            "Operator role",
            "Permit note",
            "Shift",
            "Isolation point",
            "Remarks",
        ],
        style.clone(),
    )
    .expect("parameter captions");
    ui::header(&mut pane, 0.0, 560.0, "Label and control alignment", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Parameters,
    };
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 39.0, 560.0, 160.0), reserve.clone(), style.clone(), 12.0);
        rows.text(&mut f, "Loop tag", "rows.loop", "FIC-3310", true);
        rows.text(&mut f, "Description", "rows.description", "Boiler feedwater flow", false);
        rows.choice(&mut f, "Controller mode", "rows.mode", &["Automatic", "Manual", "Cascade"], 0);
        rows.segments(&mut f, "Action", "rows.action", &["Direct", "Reverse"], 0);
        rows.check(&mut f, "", "rows.track", "Track PV in manual", true);
    }
    ui::header(&mut pane, 209.0, 560.0, "Numeric values and units", "");
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 248.0, 560.0, 224.0), reserve.clone(), style.clone(), 12.0);
        for (caption, key, initial, unit, decimals) in [
            ("Setpoint", "rows.setpoint", 248.0, "m³/h", 1),
            ("Ramp", "rows.ramp", 12.5, "%/min", 1),
            ("Sample period", "rows.sample", 500.0, "ms", 0),
            ("Deadband", "rows.deadband", 0.25, "%", 2),
            ("Totalised volume", "rows.volume", 1250400.0, "m³", 0),
        ] {
            rows.number(&mut f, caption, key, initial, 0.0, 2_000_000.0, decimals, "", unit);
        }
        let body = rows.flow("Output limits");
        f.number_in(rows.tree, body, "rows.low", 5.0, 0.0, 100.0, 1, "Lo", "%");
        f.number_in(rows.tree, body, "rows.high", 95.0, 0.0, 100.0, 1, "Hi", "%");
        let body = rows.flow("Trim");
        ui::put_control(
            rows.tree,
            body,
            Button::with_text("−").on_click(super::super::commands::click(actions, Command::Step(super::super::model::FieldKey("rows.trim"), -0.5))),
            FlexParams::fixed(32.0),
        );
        f.unit_number_with("rows.trim", 0.5, -100.0, 100.0, 2, "", "", |field| ui::put_control(rows.tree, body, field, FlexParams::fixed(90.0)));
        ui::put_control(
            rows.tree,
            body,
            Button::with_text("+").on_click(super::super::commands::click(actions, Command::Step(super::super::model::FieldKey("rows.trim"), 0.5))),
            FlexParams::fixed(32.0),
        );
        ui::put_control(rows.tree, body, Label::new("0.50 % steps").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::new(1.0, 1.0, 1.0));
    }
    ui::header(&mut pane, 481.0, 560.0, "Slider with numeric entry", "");
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 520.0, 560.0, 160.0), reserve.clone(), style.clone(), 12.0);
        for (index, (caption, key, value, max, unit, decimals)) in [
            ("Valve output", "rows.output", 48.0, 100.0, "%", 1),
            ("Kp", "rows.kp", 1.5, 10.0, "", 2),
            ("Ti", "rows.ti", 144.0, 600.0, "s", 0),
            ("Filter constant", "rows.filter", 4.0, 20.0, "s", 1),
            ("Derivative", "rows.td", 0.0, 120.0, "s", 0),
        ]
        .into_iter()
        .enumerate()
        {
            let (slider, input) = rows.slider(&mut f, caption, key, value, 0.0, max, decimals, unit);
            if index == 4 {
                for node in [
                    rows.tree.resolve_widget(&slider).expect("derivative slider"),
                    rows.tree.resolve_widget(&input).expect("derivative input"),
                ] {
                    rows.tree.request_widget_enabled(node, false).expect("disabled derivative sample");
                }
            }
        }
    }
    ui::header(&mut pane, 691.0, 560.0, "Required fields and hints", "");
    f.group = Group::Permit;
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 730.0, 560.0, 234.0), reserve, style, 12.0);
        rows.text(&mut f, "Work order *", "permit.order", "WO-88213", true);
        rows.choice(&mut f, "Operator role", "permit.operator", &["Operator 1", "Shift lead", "Maintenance"], 0);
        let body = rows.add_sized("Permit note", 52.0, widget(Flex::column().with_spacing(2.0).with_align_items(Alignment::Stretch)).capture());
        let body = rows.tree.resolve_widget(&body).expect("permit note body");
        f.text_with("permit.note", "", false, |field| ui::put_control(rows.tree, body, field, FlexParams::fixed(26.0)));
        f.feedback_with("permit.order", "Required before saving. Local sample only.", |label| ui::put_control(rows.tree, body, label, FlexParams::default()));
        rows.choice(&mut f, "Shift", "permit.shift", &["Day 06:00–18:00", "Night 18:00–06:00"], 0);
        let body = rows.flow("Isolation point");
        f.text_in(rows.tree, body, "permit.isolation", "XV-30", false);
        let matches = ui::put_control(rows.tree, body, Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::default());
        f.ui.dynamic(matches, |model| {
            let query = model.fields[&super::super::model::FieldKey("permit.isolation")].raw.to_ascii_lowercase();
            let count = ["XV-3001", "XV-3002", "XV-3003"]
                .into_iter()
                .filter(|tag| tag.to_ascii_lowercase().contains(&query))
                .count();
            format!("{count} matches")
        });
        f.area_with("permit.remarks", "Confirm the local isolation point before review.\nRecord the sample handover with the next shift.", 48.0, |area| {
            rows.add_sized("Remarks", 54.0, widget(area).capture())
        });
    }
    ui::button(&mut pane, rect(302.0, 977.0, 100.0, 26.0), "Cancel", actions, Command::Revert(Group::Permit));
    ui::tone(&mut pane, rect(410.0, 977.0, 138.0, 26.0), "Save permit", ButtonTone::Primary, actions, Command::Apply(Group::Permit));
    pane.finish();
}

fn middle(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use halcyon::{
        core::{composition::widget, layout::FlexParams},
        widgets::{
            form_row::{FormCaptionReserve, FormCaptionStyle},
            label::{Label, LabelColorRole},
        },
    };
    let mut pane = grid.scrolling(rect(560.0, 0.0, 700.0, 1016.0), 700.0, Surface::Pane);
    let style = FormCaptionStyle::default();
    let reserve = FormCaptionReserve::new(
        [
            "Position",
            "Attitude",
            "Velocity",
            "Geodetic",
            "Target offset",
            "Quaternion",
            "Pressure range",
            "Operating range",
            "Window",
            "Dwell",
            "Dose",
            "Infusion",
            "Order",
            "Outputs",
            "Priority",
            "Time in force",
            "Redundancy",
            "Recipients",
        ],
        style.clone(),
    )
    .expect("compound parameter captions");
    ui::header(&mut pane, 0.0, 700.0, "Vector fields", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Parameters,
    };
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 39.0, 700.0, 192.0), reserve.clone(), style.clone(), 12.0).with_body_minimum(552.0);
        for (row, (caption, keys, values, prefixes, units, decimals)) in [
            ("Position", ["vector.px", "vector.py", "vector.pz"], [1250.4, -318.25, 86.0], ["X", "Y", "Z"], ["m"; 3], 2),
            ("Attitude", ["vector.ax", "vector.ay", "vector.az"], [-2.4, 11.8, 274.6], ["R", "P", "Y"], ["°"; 3], 1),
            ("Velocity", ["vector.vx", "vector.vy", "vector.vz"], [14.2, -3.85, 0.4], ["N", "E", "D"], ["m/s"; 3], 2),
            ("Geodetic", ["vector.gx", "vector.gy", "vector.gz"], [56.92361, 23.97112, 1240.0], ["Lat", "Lon", "Alt"], ["°", "°", "ft"], 5),
            ("Target offset", ["vector.tx", "vector.ty", "vector.tz"], [0.3, 0.4, 0.2], ["Sup", "Inf", "Lat"], ["cm"; 3], 2),
        ]
        .into_iter()
        .enumerate()
        {
            let body = rows.flow(caption);
            for axis in 0..3 {
                let field = f.number_in(
                    rows.tree,
                    body,
                    keys[axis],
                    values[axis],
                    -1e6,
                    1e6,
                    if row == 3 && axis == 2 { 0 } else { decimals },
                    prefixes[axis],
                    units[axis],
                );
                if row == 4 {
                    f.ui.projections.push(Box::new(move |tree, model| {
                        let unit = if model.fields[&super::super::model::FieldKey("vector.offset.unit")].value.choice() == 0 {
                            "cm"
                        } else {
                            "mm"
                        };
                        tree.update_widget(&field, |field, effects| {
                            if field.affixes().suffix != unit {
                                let mut pair = field.affixes().clone();
                                pair.suffix = unit.into();
                                field.set_affixes(pair).expect("authored offset unit");
                                effects.invalidate_layout();
                                effects.invalidate_paint();
                            }
                        })
                        .expect("retained offset unit");
                    }));
                }
            }
            if row == 4 {
                f.choice_with("vector.offset.unit", &["cm", "mm"], 0, |control| ui::put_control(rows.tree, body, control, FlexParams::fixed(60.0)));
                f.check_in(rows.tree, body, "vector.offset.link", "Link", true);
            }
        }
        let body = rows.flow("Quaternion");
        for (axis, key) in ["quaternion.w", "quaternion.x", "quaternion.y", "quaternion.z"].into_iter().enumerate() {
            f.number_in(rows.tree, body, key, [0.9239, 0.0, 0.3827, 0.0][axis], -1.0, 1.0, 4, ["W", "X", "Y", "Z"][axis], "");
        }
    }

    ui::header(&mut pane, 240.0, 700.0, "Ranges and limits", "");
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 279.0, 700.0, 160.0), reserve.clone(), style.clone(), 12.0).with_body_minimum(552.0);
        let body = rows.flow("Pressure range");
        f.number_in(rows.tree, body, "limits.min", 40.0, 0.0, 100.0, 1, "Min", "bar");
        f.number_in(rows.tree, body, "limits.max", 65.0, 0.0, 100.0, 1, "Max", "bar");
        let body = rows.flow("");
        for (key, value, caption) in [
            ("limits.ll", 32.0, "LL"),
            ("limits.l", 38.0, "L"),
            ("limits.h", 68.0, "H"),
            ("limits.hh", 72.0, "HH"),
        ] {
            f.number_in(rows.tree, body, key, value, 0.0, 100.0, 1, caption, "bar");
        }
        let sender = actions.clone();
        let range = rows.add(
            "Operating range",
            widget(RangeSlider::new(0.0, 100.0, 40.0, 65.0).on_change(move |value| sender(Command::PressureRange(value.low, value.high)))).capture(),
        );
        f.ui.projections.push(Box::new(move |tree, model| {
            let low = model.fields[&super::super::model::FieldKey("limits.min")].value.number() as f32;
            let high = model.fields[&super::super::model::FieldKey("limits.max")].value.number() as f32;
            tree.update_widget(&range, |range, effects| {
                let current = range.value();
                if current.low != low || current.high != high {
                    range.set_value(low, high);
                    effects.invalidate_paint();
                }
            })
            .expect("retained pressure range");
        }));
        let sender = actions.clone();
        let window = rows.add(
            "Window",
            widget(
                halcyon::widgets::date_time_picker::DateTimePicker::new(shared.lock().expect("window model").date_window)
                    .expect("checked sample window")
                    .on_commit(move |value| sender(Command::DateWindow(value))),
            )
            .capture(),
        );
        f.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&window, |picker, effects| {
                if picker.value() != model.date_window {
                    picker.set_value(model.date_window).expect("admitted date window");
                    effects.invalidate_layout();
                }
            })
            .expect("retained date window");
        }));
        let body = rows.flow("Dwell");
        let sender = actions.clone();
        ui::put_control(
            rows.tree,
            body,
            halcyon::widgets::time_picker::TimePicker::new(shared.lock().expect("dwell model").dwell)
                .with_seconds(true)
                .on_commit(move |value| sender(Command::Dwell(value))),
            FlexParams::fixed(260.0),
        );
        ui::put_control(rows.tree, body, Label::new("h : min : s").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::default());
    }

    ui::header(&mut pane, 446.0, 700.0, "Multi-control rows", "");
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 485.0, 700.0, 128.0), reserve.clone(), style.clone(), 12.0).with_body_minimum(552.0);
        let body = rows.flow("Dose");
        f.number_in(rows.tree, body, "multi.dose", 60.0, 0.0, 1000.0, 1, "", "Gy");
        ui::put_control(rows.tree, body, Label::new("in").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::default());
        f.number_in(rows.tree, body, "multi.fractions", 30.0, 1.0, 100.0, 0, "", "fx");
        let per_fraction = ui::put_control(rows.tree, body, Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::default());
        f.ui.dynamic(per_fraction, |model| {
            format!(
                "({:.2} Gy/fx)",
                model.fields[&super::super::model::FieldKey("multi.dose")].value.number()
                    / model.fields[&super::super::model::FieldKey("multi.fractions")].value.number()
            )
        });
        let body = rows.flow("Infusion");
        f.number_in(rows.tree, body, "multi.infusion", 4.5, 0.0, 1000.0, 1, "", "mL/h");
        f.choice_in(rows.tree, body, "multi.infusion.profile", &["Standard", "Reduced", "Paused"], 0);
        let body = rows.flow("Order");
        f.segments_with("order.side", &["Buy", "Sell"], 0, |control| ui::put_control(rows.tree, body, control, FlexParams::new(0.0, 1.0, 160.0)));
        f.unit_number_with("order.quantity", 500.0, 1.0, 100000.0, 0, "", "sh", |control| {
            ui::put_control(rows.tree, body, control, FlexParams::new(1.0, 1.0, 112.0))
        });
        f.unit_number_with("order.price", 184.35, 0.01, 10000.0, 2, "", "USD", |control| {
            ui::put_control(rows.tree, body, control, FlexParams::new(1.0, 1.0, 170.0))
        });
        f.choice_with("order.kind", &["LMT", "MKT"], 0, |control| ui::put_control(rows.tree, body, control, FlexParams::new(0.0, 1.0, 89.0)));
        let body = rows.flow("Outputs");
        for (index, (key, caption)) in [
            ("outputs.archive", "Archive"),
            ("outputs.trend", "Trend"),
            ("outputs.alarm", "Alarm"),
            ("outputs.export", "Export"),
        ]
        .into_iter()
        .enumerate()
        {
            f.check_in(rows.tree, body, key, caption, index < 3);
        }
    }
    ui::header(&mut pane, 623.0, 700.0, "Choice rows", "");
    {
        let mut rows = ui::FormRows::in_reserved(&mut pane, rect(0.0, 662.0, 700.0, 128.0), reserve, style, 12.0).with_body_minimum(552.0);
        f.radios_with("choice.priority", &["Routine", "Urgent", "STAT"], 0, |control| rows.add("Priority", widget(control).capture()));
        rows.segments(&mut f, "Time in force", "choice.tif", &["DAY", "GTC", "IOC", "FOK"], 0);
        f.switch_with("choice.notify", "Enable redundant channel", true, |control| rows.add("Redundancy", widget(control).capture()));
        f.recipients_with(|control| rows.add("Recipients", widget(control).capture()));
    }
    ui::header(&mut pane, 800.0, 700.0, "Stacked labels", "");
    for (index, (caption, key, initial)) in [
        ("Vessel ID", "vessel.id", "V-3001"),
        ("Design pressure", "vessel.pressure", "100 bar"),
        ("Design temp.", "vessel.temp", "120 °C"),
        ("Material", "vessel.material", "Carbon steel"),
        ("Corrosion allow.", "vessel.corrosion", "3.0 mm"),
        ("Last inspection", "vessel.inspection", "2026-10-12"),
        ("Service", "vessel.service", "Process sample"),
        ("Volume", "vessel.volume", "42 m³"),
        ("Relief valve", "vessel.relief", "PSV-3001"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 12.0 + (index % 3) as f32 * 229.0;
        let y = 840.0 + (index / 3) as f32 * 56.0;
        f.stacked_text(&mut pane, rect(x, y, 217.0, 46.0), caption, key, initial);
    }

    pane.finish();
}

fn right(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    use super::super::model::{FieldKey, Rule, Value};
    let mut pane = pane(grid, rect(1260.0, 0.0, 660.0, 1016.0), Surface::Pane);
    ui::header(&mut pane, 0.0, 660.0, "Validation", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Parameters,
    };

    {
        use halcyon::{
            core::{
                composition::widget,
                layout::{Alignment, FlexParams},
            },
            widgets::{
                flex::Flex,
                label::{Label, LabelColorRole},
            },
        };
        let mut rows = ui::FormRows::in_pane(&mut pane, rect(0.0, 39.0, 660.0, 232.0), &["Discharge limit", "Hold time", "Gateway", "Setpoint"]);
        let mut feedback_body = |caption: &str| {
            let body = rows.add_sized(caption, 58.0, widget(Flex::column().with_spacing(2.0).with_align_items(Alignment::Stretch)).capture());
            rows.tree.resolve_widget(&body).expect("validation body")
        };
        let high_body = feedback_body("Discharge limit");
        let timeout_body = feedback_body("Hold time");
        let gateway_body = feedback_body("Gateway");
        let target_body = feedback_body("Setpoint");
        drop(feedback_body);
        let mut line = |parent| {
            let line = ui::put_control(rows.tree, parent, Flex::row().with_spacing(8.0).with_align_items(Alignment::Center), FlexParams::fixed(26.0));
            rows.tree.resolve_widget(&line).expect("validation editor line")
        };
        let high_line = line(high_body);
        let timeout_line = line(timeout_body);
        let gateway_line = line(gateway_body);
        let target_line = line(target_body);
        drop(line);
        let high = f
            .unit_number_with("validation.high", 96.0, 0.0, 85.0, 1, "", "bar", |field| ui::put_control(rows.tree, high_line, field, FlexParams::fixed(166.0)));
        presentation::field_tone(f.ui, high, |model| model.fields[&FieldKey("validation.high")].error.as_ref().map(|_| Tone::Error));
        ui::put_control(
            rows.tree,
            high_line,
            Label::new("▲  Design maximum 85.0").with_size(12.0).with_color_role(LabelColorRole::Secondary),
            FlexParams::new(1.0, 1.0, 1.0),
        );
        let error = ui::put_control(rows.tree, high_body, Label::new("").with_size(12.0), FlexParams::fixed(20.0));
        f.ui.dynamic(error.clone(), |model| {
            if model.fields[&FieldKey("validation.high")].error.is_some() {
                "▲ Exceeds vessel design pressure of 85.0 bar".into()
            } else {
                String::new()
            }
        });
        presentation::line_tone(f.ui, error, |_| Tone::Error);

        let timeout = f.unit_number_with("validation.timeout", 900.0, 0.0, 3600.0, 0, "", "s", |field| {
            ui::put_control(rows.tree, timeout_line, field, FlexParams::fixed(166.0))
        });
        presentation::field_tone(f.ui, timeout, |model| (model.fields[&FieldKey("validation.timeout")].value.number() > 600.0).then_some(Tone::Warning));
        ui::put_control(
            rows.tree,
            timeout_line,
            Label::new("▲  Recommended ≤ 600").with_size(12.0).with_color_role(LabelColorRole::Secondary),
            FlexParams::new(1.0, 1.0, 1.0),
        );
        let warning = ui::put_control(rows.tree, timeout_body, Label::new("").with_size(12.0), FlexParams::fixed(20.0));
        f.ui.dynamic(warning.clone(), |model| {
            if model.fields[&FieldKey("validation.timeout")].value.number() > 600.0 {
                "▲ Above 600 s the batch may need re-qualification".into()
            } else {
                String::new()
            }
        });
        presentation::line_tone(f.ui, warning, |_| Tone::Warning);

        let gateway = f.text_in(rows.tree, gateway_line, "validation.gateway", "192.0.2.24", true);
        presentation::field_tone(f.ui, gateway, |model| {
            Some(if model.fields[&FieldKey("validation.gateway")].raw.parse::<std::net::IpAddr>().is_ok() {
                Tone::Healthy
            } else {
                Tone::Error
            })
        });
        ui::put_control(
            rows.tree,
            gateway_line,
            halcyon::widgets::button::Button::with_text("Test").on_click(super::super::commands::click(actions, Command::TestGateway)),
            FlexParams::new(0.0, 0.0, 0.0),
        );
        let status = ui::put_control(rows.tree, gateway_body, Label::new("").with_size(12.0), FlexParams::fixed(20.0));
        f.ui.dynamic(status.clone(), |model| {
            if model.fields[&FieldKey("validation.gateway")].raw.parse::<std::net::IpAddr>().is_ok() {
                "✓ Local address syntax valid · offline, no network call".into()
            } else {
                "▲ Enter a valid local IPv4 or IPv6 address".into()
            }
        });
        presentation::line_tone(f.ui, status, |model| {
            if model.fields[&FieldKey("validation.gateway")].raw.parse::<std::net::IpAddr>().is_ok() {
                Tone::Healthy
            } else {
                Tone::Error
            }
        });

        shared.lock().expect("validation sample").register_validation_target();
        let target = f.unit_number_with("validation.target", 55.0, 0.0, 85.0, 1, "", "bar", |field| {
            ui::put_control(rows.tree, target_line, field, FlexParams::fixed(166.0))
        });
        presentation::field_tone(f.ui, target, |model| {
            let field = &model.fields[&FieldKey("validation.target")];
            (field.value != field.committed).then_some(Tone::Pending)
        });
        let committed =
            ui::put_control(rows.tree, target_line, Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::new(1.0, 1.0, 1.0));
        f.ui.dynamic(committed, |model| format!("bar · committed {:.1}", model.fields[&FieldKey("validation.target")].committed.number()));
        ui::put_control(
            rows.tree,
            target_line,
            halcyon::widgets::button::Button::with_text("Revert").on_click(super::super::commands::click(actions, Command::Revert(Group::Parameters))),
            FlexParams::new(0.0, 0.0, 0.0),
        );
        let changed = ui::put_control(rows.tree, target_body, Label::new("").with_size(12.0), FlexParams::fixed(20.0));
        f.ui.dynamic(changed.clone(), |model| {
            let field = &model.fields[&FieldKey("validation.target")];
            if field.value != field.committed {
                "Pending change · Apply or Revert".into()
            } else {
                String::new()
            }
        });
        presentation::line_tone(f.ui, changed, |_| Tone::Pending);
    }

    ui::header(&mut pane, 264.0, 660.0, "Live values and alarm states", "");
    for (index, (caption, value, unit, reading, domain, interval, limit, priority, direction)) in [
        ("Suction pressure", "12.40", "bar", Some(12.40), (0.0, 20.0), (10.0, 16.0), "10–16", 0, halcyon::widgets::readout::ValueDirection::None),
        ("Discharge pressure", "72.60", "bar", Some(72.60), (0.0, 80.0), (40.0, 68.0), "H 68", 1, halcyon::widgets::readout::ValueDirection::Above),
        ("Bearing temp.", "86.4", "°C", Some(86.4), (0.0, 100.0), (0.0, 85.0), "H 85", 2, halcyon::widgets::readout::ValueDirection::Above),
        ("Lube oil flow", "31.2", "L/min", Some(31.2), (0.0, 60.0), (20.0, 45.0), "20–45", 0, halcyon::widgets::readout::ValueDirection::None),
        ("Shaft speed", "1420", "rpm", Some(1420.0), (0.0, 1800.0), (0.0, 1500.0), "H 1500", 0, halcyon::widgets::readout::ValueDirection::None),
        ("Seal gas ΔP", "6.85", "bar", Some(6.85), (0.0, 12.0), (4.0, 10.0), "4–10", 0, halcyon::widgets::readout::ValueDirection::None),
        ("Vibration DE", "—", "mm/s", None, (0.0, 6.0), (0.0, 4.5), "stale", 0, halcyon::widgets::readout::ValueDirection::None),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 306.0 + index as f32 * 32.0;
        let emphasis = match priority {
            1 => halcyon::widgets::readout::ValueEmphasis::Critical,
            2 => halcyon::widgets::readout::ValueEmphasis::Warning,
            _ => halcyon::widgets::readout::ValueEmphasis::Neutral,
        };
        let marker = match priority {
            1 => halcyon::widgets::linear_gauge::RangeMarkerInk::Critical,
            2 => halcyon::widgets::linear_gauge::RangeMarkerInk::Warning,
            _ => halcyon::widgets::linear_gauge::RangeMarkerInk::Primary,
        };
        let range = halcyon::widgets::linear_gauge::RangePresentation::new(domain, Some(interval), reading)
            .expect("explicit sample limits")
            .with_marker_ink(marker)
            .expect("stock state role");
        let mut number = halcyon::widgets::readout::ValueReadout::new(value, unit)
            .expect("authored scalar reading")
            .with_row();
        number.set_emphasis(emphasis);
        number.set_direction(direction);
        use halcyon::{
            core::{
                composition::{flex, mount, widget},
                layout::{Alignment, FlexParams},
            },
            widgets::{
                flex::Flex,
                label::{Label, LabelColorRole},
                readout::{Priority, PriorityBadge},
            },
        };
        let parent = pane.reserve(rect(12.0, y, 642.0, 26.0), Fit::Fill);
        let row = Flex::row().with_spacing(8.0).with_align_items(Alignment::Center);
        let caption_text = caption;
        let (range, limit, number) = (
            widget(halcyon::widgets::linear_gauge::RangeIndicator::new(range)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
            widget(Label::new(limit).with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::fixed(66.0)),
            widget(number).with_flex(FlexParams::fixed(136.0)),
        );
        if priority != 0 {
            let mark = widget(PriorityBadge::new(if priority == 1 { Priority::Critical } else { Priority::Warning })).with_flex(FlexParams::fixed(16.0));
            let caption = flex(
                Flex::row().with_spacing(8.0).with_align_items(Alignment::Center),
                (mark, widget(Label::new(caption_text).with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 1.0))),
            )
            .with_flex(FlexParams::new(1.0, 1.0, 164.0));
            mount(pane.tree, parent, flex(row, (caption, range, limit, number))).expect("ordinary marked scalar row");
        } else {
            let caption =
                widget(Label::new(caption_text).with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 164.0));
            mount(pane.tree, parent, flex(row, (caption, range, limit, number))).expect("ordinary scalar row");
        }
    }

    ui::header(&mut pane, 549.0, 660.0, "Read-only, locked and dependent", "");
    {
        use halcyon::{
            core::{
                composition::widget,
                layout::{FlexParams, Justification},
            },
            widgets::{button::Button, label::Label},
        };
        let mut rows = ui::FormRows::in_pane(&mut pane, rect(0.0, 588.0, 660.0, 128.0), &["Serial number", "Firmware", "Safety trip", "Manual override"]);
        rows.add("Serial number", widget(Label::new("K21-004417-B")));
        rows.add("Firmware", widget(Label::new("4.12.3")));
        shared
            .lock()
            .expect("unlock state")
            .register(FieldKey("locked.unlock"), Group::Session, Value::Flag(false), Rule::Flag);
        let body = rows.add("Safety trip", widget(halcyon::widgets::flex::Flex::row().with_justify_content(Justification::SpaceBetween)).capture());
        let body = rows.tree.resolve_widget(&body).expect("safety field body");
        let trip = f.unit_number_with("locked.trip", 74.0, 0.0, 100.0, 1, "", "bar", |field| ui::put_control(rows.tree, body, field, FlexParams::fixed(166.0)));
        let unlock = ui::put_control(
            rows.tree,
            body,
            Button::with_text("Unlock").on_click(super::super::commands::click(actions, Command::Toggle(FieldKey("locked.unlock")))),
            FlexParams::default(),
        );
        f.ui.projections.push(Box::new(move |tree, model| {
            let enabled = model.fields[&FieldKey("locked.unlock")].value.flag();
            tree.request_widget_enabled_handle(&trip, enabled).expect("safety field availability");
            tree.update_widget(&unlock, |button, effects| {
                let text = if enabled { "Lock" } else { "Unlock" };
                if button.text.as_deref() != Some(text) {
                    button.text = Some(text.into());
                    effects.invalidate_layout();
                }
            })
            .expect("unlock caption");
        }));
        let body = rows.flow("Manual override");
        f.check_in(rows.tree, body, "locked.manual", "Enable override", false);
        let dependent = f.number_in(rows.tree, body, "locked.override", 50.0, 0.0, 100.0, 1, "", "%");
        f.ui.projections.push(Box::new(move |tree, model| {
            tree.request_widget_enabled_handle(&dependent, model.fields[&FieldKey("locked.manual")].value.flag())
                .expect("manual override availability");
        }));
    }

    ui::header(&mut pane, 759.0, 660.0, "Key–value readouts", "");
    for (column, (heading, data)) in [
        (
            "PATIENT MONITOR",
            [
                ("HR", "72", "bpm"),
                ("SpO₂", "98", "%"),
                ("Arterial mean", "93", "mmHg"),
                ("Resp. rate", "16", "/min"),
                ("EtCO₂", "38", "mmHg"),
                ("Core temp.", "37.1", "°C"),
                ("Cardiac output", "5.4", "L/min"),
                ("CVP", "8", "mmHg"),
            ],
        ),
        (
            "SPACECRAFT BUS",
            [
                ("Bus voltage", "28.04", "V"),
                ("Battery charge", "91.5", "%"),
                ("Downlink SNR", "14.2", "dB"),
                ("Cabin temp.", "21.6", "°C"),
                ("Cabin pressure", "101.2", "kPa"),
                ("Propellant", "412", "kg"),
                ("Solar array", "3.86", "kW"),
                ("Wheel speed", "2140", "rpm"),
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 12.0 + column as f32 * 324.0;
        ui::muted(&mut pane, rect(x, 797.0, 312.0, 18.0), heading);
        for (row, (caption, value, unit)) in data.into_iter().enumerate() {
            let y = 819.0 + row as f32 * 24.0;
            pane.add(
                rect(x, y, 312.0, 24.0),
                Fit::Fill,
                halcyon::widgets::readout::ValueReadout::new(value, unit)
                    .expect("authored reading")
                    .with_row_caption(caption)
                    .expect("authored key"),
            );
        }
    }

    pane.finish();
}
