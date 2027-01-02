//! Inline and real modal contents share one independent local confirmation target.
use super::*;
use halcyon::{
    core::{composition::widget, layout::FlexParams},
    widgets::{
        flex::{Flex, MessageBandStyle},
        label::{Label, LabelColorRole},
        readout::{Priority, PriorityBadge, ValueReadout},
    },
};

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui, kind: DialogKind, live: bool) {
    let trip = kind != DialogKind::Setpoint;
    let body = compose::column(tree, parent, FlexParams::fixed(if trip { 198.0 } else { 394.0 }), 5.0);
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: if trip { Group::Trip } else { Group::Setpoint },
    };
    let style = if trip { MessageBandStyle::Critical } else { MessageBandStyle::Warning };
    let band = compose::flow(tree, body, Flex::row().with_message_band(style), FlexParams::fixed(if trip { 44.0 } else { 32.0 }));
    compose::put(tree, band, PriorityBadge::new(if trip { Priority::Critical } else { Priority::Warning }), FlexParams::new(0.0, 0.0, 0.0));
    let prose = compose::column(tree, band, FlexParams::new(1.0, 1.0, 1.0), 0.0);
    compose::put(
        tree,
        prose,
        Label::new(if trip {
            "Confirm the simulated equipment stop"
        } else {
            "New setpoint is within 2 bar of the high alarm"
        })
        .with_feedback_ink(style.foreground()),
        FlexParams::default(),
    );
    if trip {
        compose::put(
            tree,
            prose,
            Label::new("This affects only the local equipment sample.")
                .with_size(12.0)
                .with_color_role(LabelColorRole::Secondary),
            FlexParams::default(),
        );
        let readings = compose::column(tree, body, FlexParams::fixed(66.0), 0.0);
        for (caption, value, unit) in [
            ("Lube oil pressure", "2.38", "bar"),
            ("Standby pump", "Available", ""),
            ("Last standby test", "2026-12-28 · Pass", ""),
        ] {
            compose::put(
                tree,
                readings,
                ValueReadout::new(value, unit)
                    .expect("confirmation reading")
                    .with_row_caption(caption)
                    .expect("confirmation key"),
                FlexParams::fixed(22.0),
            );
        }
        let tag = if kind == DialogKind::Stop {
            let model = shared.lock().expect("stop subject");
            model.assets[model.selected_asset].tag
        } else {
            "P-2150A"
        };
        let mut rows = ui::FormRows::styled(tree, body, &["Type tag to confirm"], halcyon::widgets::form_row::FormCaptionStyle::default(), 0.0);
        let input = rows.text(&mut f, "Type tag to confirm", "trip.tag", "", true);
        rows.tree
            .update_widget(&input, |input, effects| {
                input.set_placeholder(tag);
                effects.invalidate_paint();
            })
            .expect("confirmation tag hint");
    } else {
        use halcyon::widgets::form_row::{FormCaptionReserve, FormCaptionStyle};
        let style = FormCaptionStyle::default();
        let reserve = FormCaptionReserve::new(["Equipment", "Loop", "New setpoint", "Ramp rate", "Reason", "Approver"], style.clone())
            .expect("dialog captions")
            .with_spacing(0.0, 10.0)
            .expect("dialog spacing");
        {
            let mut rows = ui::FormRows::reserved(tree, body, reserve.clone(), style.clone(), 0.0).with_row_height(24.0, 1.0);
            rows.add("Equipment", widget(Label::new("K-2102 · Export compressor")));
            rows.add("Loop", widget(Label::new("PIC-2041")));
        }
        // Register the independent draft before preparing the three readings.
        {
            let mut model = shared.lock().expect("setpoint draft");
            model.register(
                FieldKey("setpoint.target"),
                Group::Setpoint,
                Value::Number(66.5),
                Rule::Number {
                    min:      40.0,
                    max:      68.0,
                    decimals: 1,
                },
            );
        }
        let well = compose::surface(tree, body, FlexParams::fixed(70.0), SurfaceRole::DataWell, None);
        let values = compose::row(tree, well, FlexParams::new(1.0, 1.0, 1.0), 0.0);
        let initial = {
            let model = shared.lock().expect("initial independent setpoint readouts");
            (model.compressor_target, model.fields[&FieldKey("setpoint.target")].value.number())
        };
        for (index, caption) in ["CURRENT", "NEW", "CHANGE"].into_iter().enumerate() {
            if index != 0 {
                compose::put(tree, values, halcyon::widgets::divider::Divider::vertical(), FlexParams::default());
            }
            let cell = compose::padded(tree, values, FlexParams::new(1.0, 1.0, 1.0), compose::inset(10.0, 4.0), 0.0);
            compose::put(tree, cell, Label::new(caption).with_size(12.0).with_color_role(LabelColorRole::Secondary), FlexParams::fixed(18.0));
            let text = match index {
                0 => format!("{:.1}", initial.0),
                1 => format!("{:.1}", initial.1),
                _ => format!("{:+.1}", initial.1 - initial.0),
            };
            let number = compose::put(
                tree,
                cell,
                ValueReadout::new(text, "bar")
                    .expect("setpoint readout text")
                    .with_size(halcyon::widgets::readout::ValueReadoutSize::Large),
                FlexParams::fixed(40.0),
            );
            f.ui.projections.push(Box::new(move |tree, model| {
                let target = model.fields[&FieldKey("setpoint.target")].value.number();
                let text = match index {
                    0 => format!("{:.1}", model.compressor_target),
                    1 => format!("{target:.1}"),
                    _ => format!("{:+.1}", target - model.compressor_target),
                };
                tree.update_widget(&number, |number, effects| {
                    if number.set_content(text, "bar").expect("setpoint readout text") {
                        effects.invalidate_paint();
                    }
                })
                .expect("independent setpoint readout");
            }));
        }
        {
            let mut rows = ui::FormRows::reserved(tree, body, reserve, style, 0.0);
            rows.number(&mut f, "New setpoint", "setpoint.target", 66.5, 40.0, 68.0, 1, "", "bar");
            rows.number(&mut f, "Ramp rate", "setpoint.ramp", 2.0, 0.1, 10.0, 1, "", "bar/min");
            rows.text(&mut f, "Reason", "setpoint.reason", "Local sample review", true);
            rows.choice(&mut f, "Approver", "setpoint.approver", &["Shift lead", "Operator 1"], 0);
        }
        let review = compose::row(tree, body, FlexParams::fixed(26.0), 0.0);
        f.check(tree, review, "setpoint.approved", "I reviewed this simulated change", false);
        compose::put(
            tree,
            body,
            Label::new("Logged to the local sample history")
                .with_size(12.0)
                .with_color_role(LabelColorRole::Secondary),
            FlexParams::fixed(18.0),
        );
    }
    let footer = compose::commands(tree, body, 0.0);
    ui::button(
        tree,
        footer,
        "Cancel",
        actions,
        if live {
            Command::CloseDialog
        } else {
            Command::Revert(if trip { Group::Trip } else { Group::Setpoint })
        },
    );
    ui::tone(
        tree,
        footer,
        if trip {
            if kind == DialogKind::Stop { "Stop compressor" } else { "Trip pump" }
        } else {
            "Apply setpoint"
        },
        if trip { ButtonTone::Danger } else { ButtonTone::Primary },
        actions,
        if live { Command::Confirm(kind) } else { Command::Dialog(kind) },
    );
}
