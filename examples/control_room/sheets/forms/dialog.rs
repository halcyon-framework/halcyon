//! Inline and real modal contents share one independent local confirmation target.

use super::*;

pub(super) fn mount(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    shared: &Shared,
    actions: &Actions,
    ui: &mut Ui,
    kind: DialogKind,
    live: bool,
) {
    let trip = kind != DialogKind::Setpoint;
    let height = if trip { 198.0 } else { 394.0 };
    let mut body = GridBuilder::new(tree, parent, 468.0, height, Surface::None);
    body.caption_columns(&[if trip { (rect(0.0, 118.0, 468.0, 26.0), 180.0) } else { (rect(0.0, 40.0, 468.0, 260.0), 122.0) }]);
    let mut f = Fields {
        shared,
        actions,
        ui,
        group: if trip { Group::Trip } else { Group::Setpoint },
    };
    use halcyon::{
        core::{
            composition::{flex, widget},
            layout::FlexParams,
        },
        widgets::{
            flex::{Flex, MessageBandStyle},
            label::{Label, LabelColorRole},
            readout::{Priority, PriorityBadge, ValueReadout},
        },
    };
    let style = if trip { MessageBandStyle::Critical } else { MessageBandStyle::Warning };
    let mark = widget(PriorityBadge::new(if trip { Priority::Critical } else { Priority::Warning })).with_flex(FlexParams::new(0.0, 0.0, 0.0));
    let message = widget(
        Label::new(if trip {
            "Confirm the simulated equipment stop"
        } else {
            "New setpoint is within 2 bar of the high alarm"
        })
        .with_feedback_ink(style.foreground()),
    );
    if trip {
        ui::message_band(
            &mut body,
            rect(0.0, 0.0, 468.0, 44.0),
            style,
            (
                mark,
                flex(
                    Flex::column(),
                    (
                        message,
                        widget(
                            Label::new("This affects only the local equipment sample.")
                                .with_size(12.0)
                                .with_color_role(LabelColorRole::Secondary),
                        ),
                    ),
                )
                .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
            ),
        );
    } else {
        ui::message_band(&mut body, rect(0.0, 0.0, 468.0, 32.0), style, (mark, message.with_flex(FlexParams::new(1.0, 1.0, 1.0))));
    }

    if trip {
        for (index, (caption, value, unit)) in [
            ("Lube oil pressure", "2.38", "bar"),
            ("Standby pump", "Available", ""),
            ("Last standby test", "2026-12-28 · Pass", ""),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 48.0 + index as f32 * 22.0;
            body.add(
                rect(0.0, y, 468.0, 22.0),
                Fit::Fill,
                ValueReadout::new(value, unit)
                    .expect("confirmation reading")
                    .with_row_caption(caption)
                    .expect("confirmation key"),
            );
        }

        let tag = if kind == DialogKind::Stop {
            let model = shared.lock().expect("stop subject");
            model.assets[model.selected_asset].tag
        } else {
            "P-2150A"
        };
        ui::caption(&mut body, rect(0.0, 118.0, 170.0, 26.0), "Type tag to confirm");
        let input = f.text(&mut body, rect(180.0, 118.0, 288.0, 26.0), "trip.tag", "", true);
        body.tree
            .update_widget(&input, |input, effects| {
                input.set_placeholder(tag);
                effects.invalidate_paint();
            })
            .expect("confirmation tag hint");
    } else {
        ui::caption(&mut body, rect(0.0, 40.0, 112.0, 22.0), "Equipment");
        ui::label(&mut body, rect(122.0, 40.0, 346.0, 22.0), "K-2102 · Export compressor");
        ui::caption(&mut body, rect(0.0, 64.0, 112.0, 22.0), "Loop");
        ui::label(&mut body, rect(122.0, 64.0, 346.0, 22.0), "PIC-2041");
        // Register before preparing the three real readout columns.
        f.number(&mut body, rect(122.0, 178.0, 346.0, 26.0), "setpoint.target", 66.5, 40.0, 68.0, 1);
        let well_parent = body.reserve(rect(0.0, 96.0, 468.0, 70.0), Fit::Fill);
        let mut well = GridBuilder::new(body.tree, well_parent, 468.0, 70.0, Surface::Well);
        let initial = {
            let model = shared.lock().expect("initial independent setpoint readouts");
            (model.compressor_target, model.fields[&FieldKey("setpoint.target")].value.number())
        };
        for (index, caption) in ["CURRENT", "NEW", "CHANGE"].into_iter().enumerate() {
            let x = index as f32 * 156.0;
            ui::muted(&mut well, rect(x + 10.0, 4.0, 136.0, 18.0), caption);
            let text = match index {
                0 => format!("{:.1}", initial.0),
                1 => format!("{:.1}", initial.1),
                _ => format!("{:+.1}", initial.1 - initial.0),
            };
            let number = well.add(
                rect(x + 10.0, 22.0, 136.0, 44.0),
                Fit::Fill,
                halcyon::widgets::readout::ValueReadout::new(&text, "bar")
                    .expect("setpoint readout text")
                    .with_size(halcyon::widgets::readout::ValueReadoutSize::Large),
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
            if index != 0 {
                well.seam(x, 8.0, 1.0, 54.0);
            }
        }

        well.finish();
        ui::caption(&mut body, rect(0.0, 178.0, 112.0, 26.0), "New setpoint");
        ui::caption(&mut body, rect(0.0, 210.0, 112.0, 26.0), "Ramp rate");
        f.unit_number(&mut body, rect(122.0, 210.0, 346.0, 26.0), "setpoint.ramp", 2.0, 0.1, 10.0, 1, "", "bar/min");
        ui::caption(&mut body, rect(0.0, 242.0, 112.0, 26.0), "Reason");
        f.text(&mut body, rect(122.0, 242.0, 346.0, 26.0), "setpoint.reason", "Local sample review", true);
        ui::caption(&mut body, rect(0.0, 274.0, 112.0, 26.0), "Approver");
        f.choice(&mut body, rect(122.0, 274.0, 346.0, 26.0), "setpoint.approver", &["Shift lead", "Operator 1"], 0);
        f.check(&mut body, rect(0.0, 310.0, 468.0, 26.0), "setpoint.approved", "I reviewed this simulated change", false);
        ui::muted(&mut body, rect(0.0, 336.0, 468.0, 18.0), "Logged to the local sample history");
    }

    let footer_y = if trip { 156.0 } else { 352.0 };
    let footer_parent = body.reserve(rect(0.0, footer_y, 468.0, 42.0), Fit::Fill);
    let mut footer = GridBuilder::new(body.tree, footer_parent, 468.0, 42.0, Surface::Chrome);
    footer.seam(0.0, 0.0, 468.0, 1.0);
    ui::button(
        &mut footer,
        rect(192.0, 8.0, 100.0, 26.0),
        "Cancel",
        actions,
        if live {
            Command::CloseDialog
        } else {
            Command::Revert(if trip { Group::Trip } else { Group::Setpoint })
        },
    );
    ui::tone(
        &mut footer,
        rect(304.0, 8.0, 164.0, 26.0),
        if trip {
            if kind == DialogKind::Stop { "Stop compressor" } else { "Trip pump" }
        } else {
            "Apply setpoint"
        },
        if trip { ButtonTone::Danger } else { ButtonTone::Primary },
        actions,
        if live { Command::Confirm(kind) } else { Command::Dialog(kind) },
    );
    footer.finish();
    body.finish();
}
