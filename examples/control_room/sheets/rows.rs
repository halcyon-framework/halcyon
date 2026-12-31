//! Aligned parameter rows, validation and linked real numeric/slider inputs.

use super::{
    super::{
        commands::{Actions, Command},
        layout::{Fit, GridBuilder, Surface},
        model::{Group, Shared},
        presentation::{self, Tone},
        ui::{self, Fields, Ui, rect},
    },
    pane, row_caption,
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
    let mut pane = pane(grid, rect(0.0, 0.0, 560.0, 1016.0), Surface::Pane);
    ui::header(&mut pane, 0.0, 560.0, "Label and control alignment", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Parameters,
    };
    row_caption(&mut pane, 42.0, "Loop tag");
    f.text(&mut pane, rect(152.0, 42.0, 396.0, 26.0), "rows.loop", "FIC-3310", true);
    row_caption(&mut pane, 74.0, "Description");
    f.text(&mut pane, rect(152.0, 74.0, 396.0, 26.0), "rows.description", "Boiler feedwater flow", false);
    row_caption(&mut pane, 106.0, "Controller mode");
    f.choice(&mut pane, rect(152.0, 106.0, 396.0, 26.0), "rows.mode", &["Automatic", "Manual", "Cascade"], 0);
    row_caption(&mut pane, 138.0, "Action");
    f.segments(&mut pane, rect(152.0, 138.0, 396.0, 26.0), "rows.action", &["Direct", "Reverse"], 0);
    f.check(&mut pane, rect(152.0, 170.0, 396.0, 26.0), "rows.track", "Track PV in manual", true);
    ui::header(&mut pane, 209.0, 560.0, "Numeric values and units", "");
    for (index, (caption, key, initial, unit, decimals)) in [
        ("Setpoint", "rows.setpoint", 248.0, "m³/h", 1),
        ("Ramp", "rows.ramp", 12.5, "%/min", 1),
        ("Sample period", "rows.sample", 500.0, "ms", 0),
        ("Deadband", "rows.deadband", 0.25, "%", 2),
        ("Totalised volume", "rows.volume", 1250400.0, "m³", 0),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 251.0 + index as f32 * 32.0;
        row_caption(&mut pane, y, caption);
        f.unit_number(&mut pane, rect(152.0, y, 396.0, 26.0), key, initial, 0.0, 2_000_000.0, decimals, "", unit);
    }

    row_caption(&mut pane, 411.0, "Output limits");
    f.unit_number(&mut pane, rect(152.0, 411.0, 194.0, 26.0), "rows.low", 5.0, 0.0, 100.0, 1, "Lo", "%");
    f.unit_number(&mut pane, rect(354.0, 411.0, 194.0, 26.0), "rows.high", 95.0, 0.0, 100.0, 1, "Hi", "%");
    row_caption(&mut pane, 443.0, "Trim");
    let trim = pane.reserve(rect(152.0, 443.0, 166.0, 26.0), Fit::Action);
    let mut trim = GridBuilder::new(pane.tree, trim, 166.0, 26.0, Surface::None);
    trim.fixed_columns();
    ui::button(&mut trim, rect(0.0, 0.0, 32.0, 26.0), "−", actions, Command::Step(super::super::model::FieldKey("rows.trim"), -0.5));
    f.number(&mut trim, rect(38.0, 0.0, 90.0, 26.0), "rows.trim", 0.5, -100.0, 100.0, 2);
    ui::button(&mut trim, rect(134.0, 0.0, 32.0, 26.0), "+", actions, Command::Step(super::super::model::FieldKey("rows.trim"), 0.5));
    trim.finish();
    ui::muted(&mut pane, rect(324.0, 443.0, 210.0, 26.0), "0.50 % steps");
    ui::header(&mut pane, 481.0, 560.0, "Slider with numeric entry", "");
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
        let y = 523.0 + index as f32 * 32.0;
        row_caption(&mut pane, y, caption);
        let (slider, input) = f.slider_number(&mut pane, rect(152.0, y, 396.0, 26.0), key, value, 0.0, max, decimals, unit);
        if index == 4 {
            for node in [
                pane.tree.resolve_widget(&slider).expect("derivative slider"),
                pane.tree.resolve_widget(&input).expect("derivative input"),
            ] {
                pane.tree.request_widget_enabled(node, false).expect("disabled derivative sample");
            }
        }
    }

    ui::header(&mut pane, 691.0, 560.0, "Required fields and hints", "");
    f.group = Group::Permit;
    row_caption(&mut pane, 733.0, "Work order *");
    f.text(&mut pane, rect(152.0, 733.0, 396.0, 26.0), "permit.order", "WO-88213", true);
    row_caption(&mut pane, 765.0, "Operator role");
    f.choice(&mut pane, rect(152.0, 765.0, 396.0, 26.0), "permit.operator", &["Operator 1", "Shift lead", "Maintenance"], 0);
    row_caption(&mut pane, 797.0, "Permit note");
    f.text(&mut pane, rect(152.0, 797.0, 396.0, 26.0), "permit.note", "", false);
    f.feedback(&mut pane, rect(152.0, 825.0, 396.0, 18.0), "permit.order", "Required before saving. Local sample only.");
    row_caption(&mut pane, 849.0, "Shift");
    f.choice(&mut pane, rect(152.0, 849.0, 396.0, 26.0), "permit.shift", &["Day 06:00–18:00", "Night 18:00–06:00"], 0);
    row_caption(&mut pane, 881.0, "Isolation point");
    f.text(&mut pane, rect(152.0, 881.0, 270.0, 26.0), "permit.isolation", "XV-30", false);
    let matches = ui::muted(&mut pane, rect(430.0, 881.0, 118.0, 26.0), "");
    f.ui.dynamic(matches, |model| {
        let query = model.fields[&super::super::model::FieldKey("permit.isolation")].raw.to_ascii_lowercase();
        let count = ["XV-3001", "XV-3002", "XV-3003"]
            .into_iter()
            .filter(|tag| tag.to_ascii_lowercase().contains(&query))
            .count();
        format!("{count} matches")
    });
    row_caption(&mut pane, 913.0, "Remarks");
    f.area(
        &mut pane,
        rect(152.0, 913.0, 396.0, 48.0),
        "permit.remarks",
        "Confirm the local isolation point before review.\nRecord the sample handover with the next shift.",
    );
    ui::button(&mut pane, rect(302.0, 977.0, 100.0, 26.0), "Cancel", actions, Command::Revert(Group::Permit));
    ui::tone(&mut pane, rect(410.0, 977.0, 138.0, 26.0), "Save permit", ButtonTone::Primary, actions, Command::Apply(Group::Permit));
    pane.finish();
}

fn middle(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    // Joined vectors and their units need their ordinary readable widths.
    // The pane remains docked; only its dense content scrolls when constrained.
    let mut pane = grid.scrolling(rect(560.0, 0.0, 700.0, 1016.0), 700.0, Surface::Pane);
    ui::header(&mut pane, 0.0, 700.0, "Vector fields", "");
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: Group::Parameters,
    };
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
        let y = 42.0 + row as f32 * 32.0;
        row_caption(&mut pane, y, caption);
        for axis in 0..3 {
            let width = if row == 4 { 140.0 } else { 179.0 };
            let step = if row == 4 { 146.0 } else { 185.0 };
            let field = f.unit_number(
                &mut pane,
                rect(133.0 + axis as f32 * step, y, width, 26.0),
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
    }

    f.choice(&mut pane, rect(573.0, 170.0, 60.0, 26.0), "vector.offset.unit", &["cm", "mm"], 0);
    f.check(&mut pane, rect(641.0, 170.0, 52.0, 26.0), "vector.offset.link", "Link", true);
    row_caption(&mut pane, 202.0, "Quaternion");
    for (axis, key) in ["quaternion.w", "quaternion.x", "quaternion.y", "quaternion.z"].into_iter().enumerate() {
        f.unit_number(
            &mut pane,
            rect(133.0 + axis as f32 * 140.0, 202.0, 134.0, 26.0),
            key,
            [0.9239, 0.0, 0.3827, 0.0][axis],
            -1.0,
            1.0,
            4,
            ["W", "X", "Y", "Z"][axis],
            "",
        );
    }

    ui::header(&mut pane, 240.0, 700.0, "Ranges and limits", "");
    row_caption(&mut pane, 282.0, "Pressure range");
    f.unit_number(&mut pane, rect(133.0, 282.0, 276.0, 26.0), "limits.min", 40.0, 0.0, 100.0, 1, "Min", "bar");
    f.unit_number(&mut pane, rect(417.0, 282.0, 276.0, 26.0), "limits.max", 65.0, 0.0, 100.0, 1, "Max", "bar");
    for (index, (key, value, caption)) in [
        ("limits.ll", 32.0, "LL"),
        ("limits.l", 38.0, "L"),
        ("limits.h", 68.0, "H"),
        ("limits.hh", 72.0, "HH"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 133.0 + index as f32 * 140.0;
        f.unit_number(&mut pane, rect(x, 314.0, 134.0, 26.0), key, value, 0.0, 100.0, 1, caption, "bar");
    }

    row_caption(&mut pane, 346.0, "Operating range");
    let sender = actions.clone();
    let range = pane.add(
        rect(133.0, 346.0, 555.0, 26.0),
        Fit::Control,
        RangeSlider::new(0.0, 100.0, 40.0, 65.0).on_change(move |value| sender(Command::PressureRange(value.low, value.high))),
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
    row_caption(&mut pane, 378.0, "Window");
    let sender = actions.clone();
    let window = pane.add(
        rect(133.0, 378.0, 555.0, 26.0),
        Fit::Control,
        halcyon::widgets::date_time_picker::DateTimePicker::new(shared.lock().expect("window model").date_window)
            .expect("checked sample window")
            .on_commit(move |value| sender(Command::DateWindow(value))),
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
    row_caption(&mut pane, 410.0, "Dwell");
    let sender = actions.clone();
    pane.add(
        rect(133.0, 410.0, 260.0, 26.0),
        Fit::Control,
        halcyon::widgets::time_picker::TimePicker::new(shared.lock().expect("dwell model").dwell)
            .with_seconds(true)
            .on_commit(move |value| sender(Command::Dwell(value))),
    );
    ui::muted(&mut pane, rect(405.0, 410.0, 283.0, 26.0), "h : min : s");
    ui::header(&mut pane, 446.0, 700.0, "Multi-control rows", "");
    row_caption(&mut pane, 488.0, "Dose");
    f.unit_number(&mut pane, rect(133.0, 488.0, 160.0, 26.0), "multi.dose", 60.0, 0.0, 1000.0, 1, "", "Gy");
    ui::muted(&mut pane, rect(301.0, 488.0, 22.0, 26.0), "in");
    f.unit_number(&mut pane, rect(327.0, 488.0, 150.0, 26.0), "multi.fractions", 30.0, 1.0, 100.0, 0, "", "fx");
    let per_fraction = ui::muted(&mut pane, rect(489.0, 488.0, 204.0, 26.0), "");
    f.ui.dynamic(per_fraction, |model| {
        format!(
            "({:.2} Gy/fx)",
            model.fields[&super::super::model::FieldKey("multi.dose")].value.number()
                / model.fields[&super::super::model::FieldKey("multi.fractions")].value.number()
        )
    });
    row_caption(&mut pane, 520.0, "Infusion");
    f.unit_number(&mut pane, rect(133.0, 520.0, 220.0, 26.0), "multi.infusion", 4.5, 0.0, 1000.0, 1, "", "mL/h");
    f.choice(&mut pane, rect(365.0, 520.0, 328.0, 26.0), "multi.infusion.profile", &["Standard", "Reduced", "Paused"], 0);
    row_caption(&mut pane, 552.0, "Order");
    f.segments(&mut pane, rect(133.0, 552.0, 160.0, 26.0), "order.side", &["Buy", "Sell"], 0);
    f.unit_number(&mut pane, rect(301.0, 552.0, 112.0, 26.0), "order.quantity", 500.0, 1.0, 100000.0, 0, "", "sh");
    f.unit_number(&mut pane, rect(421.0, 552.0, 170.0, 26.0), "order.price", 184.35, 0.01, 10000.0, 2, "", "USD");
    f.choice(&mut pane, rect(599.0, 552.0, 89.0, 26.0), "order.kind", &["LMT", "MKT"], 0);
    row_caption(&mut pane, 584.0, "Outputs");
    for (index, (key, caption)) in [
        ("outputs.archive", "Archive"),
        ("outputs.trend", "Trend"),
        ("outputs.alarm", "Alarm"),
        ("outputs.export", "Export"),
    ]
    .into_iter()
    .enumerate()
    {
        f.check(&mut pane, rect(133.0 + index as f32 * 140.0, 584.0, 132.0, 26.0), key, caption, index < 3);
    }

    ui::header(&mut pane, 623.0, 700.0, "Choice rows", "");
    row_caption(&mut pane, 665.0, "Priority");
    f.radios(&mut pane, rect(133.0, 665.0, 555.0, 26.0), "choice.priority", &["Routine", "Urgent", "STAT"], 0);
    row_caption(&mut pane, 697.0, "Time in force");
    f.segments(&mut pane, rect(133.0, 697.0, 555.0, 26.0), "choice.tif", &["DAY", "GTC", "IOC", "FOK"], 0);
    row_caption(&mut pane, 729.0, "Redundancy");
    f.switch(&mut pane, rect(133.0, 729.0, 555.0, 26.0), "choice.notify", "Enable redundant channel", true);
    row_caption(&mut pane, 761.0, "Recipients");
    f.recipients(&mut pane, rect(133.0, 761.0, 555.0, 26.0));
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

    row_caption(&mut pane, 42.0, "Discharge limit");
    let high = f.number(&mut pane, rect(142.0, 42.0, 166.0, 26.0), "validation.high", 96.0, 0.0, 85.0, 1);
    presentation::field_tone(f.ui, high, |model| model.fields[&FieldKey("validation.high")].error.as_ref().map(|_| Tone::Error));
    ui::muted(&mut pane, rect(316.0, 42.0, 280.0, 26.0), "bar   ▲  Design maximum 85.0");
    let error = ui::muted(&mut pane, rect(142.0, 70.0, 506.0, 20.0), "");
    f.ui.dynamic(error.clone(), |model| {
        if model.fields[&FieldKey("validation.high")].error.is_some() {
            "▲ Exceeds vessel design pressure of 85.0 bar".into()
        } else {
            String::new()
        }
    });
    presentation::line_tone(f.ui, error, |_| Tone::Error);

    row_caption(&mut pane, 100.0, "Hold time");
    let timeout = f.number(&mut pane, rect(142.0, 100.0, 166.0, 26.0), "validation.timeout", 900.0, 0.0, 3600.0, 0);
    presentation::field_tone(f.ui, timeout, |model| (model.fields[&FieldKey("validation.timeout")].value.number() > 600.0).then_some(Tone::Warning));
    ui::muted(&mut pane, rect(316.0, 100.0, 280.0, 26.0), "s   ▲  Recommended ≤ 600");
    let warning = ui::muted(&mut pane, rect(142.0, 128.0, 506.0, 20.0), "");
    f.ui.dynamic(warning.clone(), |model| {
        if model.fields[&FieldKey("validation.timeout")].value.number() > 600.0 {
            "▲ Above 600 s the batch may need re-qualification".into()
        } else {
            String::new()
        }
    });
    presentation::line_tone(f.ui, warning, |_| Tone::Warning);

    row_caption(&mut pane, 158.0, "Gateway");
    let gateway = f.text(&mut pane, rect(142.0, 158.0, 330.0, 26.0), "validation.gateway", "192.0.2.24", true);
    presentation::field_tone(f.ui, gateway, |model| {
        Some(if model.fields[&FieldKey("validation.gateway")].raw.parse::<std::net::IpAddr>().is_ok() {
            Tone::Healthy
        } else {
            Tone::Error
        })
    });
    ui::button(&mut pane, rect(484.0, 158.0, 164.0, 26.0), "Test", actions, Command::TestGateway);
    let status = ui::muted(&mut pane, rect(142.0, 186.0, 506.0, 20.0), "");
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

    row_caption(&mut pane, 216.0, "Setpoint");
    shared.lock().expect("validation sample").register_validation_target();
    let target = f.number(&mut pane, rect(142.0, 216.0, 166.0, 26.0), "validation.target", 55.0, 0.0, 85.0, 1);
    presentation::field_tone(f.ui, target, |model| {
        let field = &model.fields[&FieldKey("validation.target")];
        (field.value != field.committed).then_some(Tone::Pending)
    });
    let committed = ui::muted(&mut pane, rect(316.0, 216.0, 190.0, 26.0), "");
    f.ui.dynamic(committed, |model| format!("bar · committed {:.1}", model.fields[&FieldKey("validation.target")].committed.number()));
    let changed = ui::muted(&mut pane, rect(142.0, 244.0, 506.0, 20.0), "");
    f.ui.dynamic(changed.clone(), |model| {
        let field = &model.fields[&FieldKey("validation.target")];
        if field.value != field.committed {
            "Pending change · Apply or Revert".into()
        } else {
            String::new()
        }
    });
    presentation::line_tone(f.ui, changed, |_| Tone::Pending);
    ui::button(&mut pane, rect(520.0, 216.0, 128.0, 26.0), "Revert", actions, Command::Revert(Group::Parameters));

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
        let (caption, range, limit, number) = (
            widget(Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::new(1.0, 1.0, 164.0)),
            widget(halcyon::widgets::linear_gauge::RangeIndicator::new(range)).with_flex(FlexParams::new(1.0, 1.0, 1.0)),
            widget(Label::new(limit).with_size(12.0).with_color_role(LabelColorRole::Secondary)).with_flex(FlexParams::fixed(66.0)),
            widget(number).with_flex(FlexParams::fixed(136.0)),
        );
        if priority != 0 {
            let mark = widget(PriorityBadge::new(if priority == 1 { Priority::Critical } else { Priority::Warning })).with_flex(FlexParams::fixed(16.0));
            mount(pane.tree, parent, flex(row, (mark, caption, range, limit, number))).expect("ordinary marked scalar row");
        } else {
            mount(pane.tree, parent, flex(row, (caption, range, limit, number))).expect("ordinary scalar row");
        }
    }

    ui::header(&mut pane, 549.0, 660.0, "Read-only, locked and dependent", "");
    row_caption(&mut pane, 591.0, "Serial number");
    ui::label(&mut pane, rect(142.0, 591.0, 506.0, 26.0), "K21-004417-B");
    row_caption(&mut pane, 623.0, "Firmware");
    ui::label(&mut pane, rect(142.0, 623.0, 506.0, 26.0), "4.12.3");
    shared
        .lock()
        .expect("unlock state")
        .register(FieldKey("locked.unlock"), Group::Session, Value::Flag(false), Rule::Flag);
    row_caption(&mut pane, 655.0, "Safety trip");
    let trip = f.number(&mut pane, rect(142.0, 655.0, 166.0, 26.0), "locked.trip", 74.0, 0.0, 100.0, 1);
    ui::muted(&mut pane, rect(316.0, 655.0, 60.0, 26.0), "bar");
    let unlock = ui::button(&mut pane, rect(520.0, 655.0, 128.0, 26.0), "Unlock", actions, Command::Toggle(FieldKey("locked.unlock")));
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
    row_caption(&mut pane, 687.0, "Manual override");
    f.check(&mut pane, rect(142.0, 687.0, 210.0, 26.0), "locked.manual", "Enable override", false);
    let dependent = f.number(&mut pane, rect(394.0, 687.0, 166.0, 26.0), "locked.override", 50.0, 0.0, 100.0, 1);
    ui::muted(&mut pane, rect(568.0, 687.0, 80.0, 26.0), "%");
    f.ui.projections.push(Box::new(move |tree, model| {
        tree.request_widget_enabled_handle(&dependent, model.fields[&FieldKey("locked.manual")].value.flag())
            .expect("manual override availability");
    }));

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
