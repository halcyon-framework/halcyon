//! A bounded cell-state sample with ordinary selection, checks and numeric fields.

use super::{
    super::super::{
        model::{Rule, Value},
        presentation::{EndLabel, Tone},
    },
    *,
};
use halcyon::widgets::{button::Button, checkbox::Checkbox};

const ROWS: [(&str, &str, &str, &str, &str, &str); 9] = [
    ("PT-2041", "Discharge pressure", "11.82", "bar", "12.50", "Normal"),
    ("FT-2042", "Export flow", "412.6", "m³/h", "480", "Normal"),
    ("TT-2043", "Bearing temperature", "▲ 86.4", "°C", "85", "High"),
    ("PT-2044", "Seal gas pressure", "▼ 3.12", "bar", "3.50", "Low-low"),
    ("LT-2045", "Scrubber level", "41.0", "%", "75.0", "Normal"),
    ("VT-2046", "Vibration DE", "2.84", "mm/s", "4.50", "Normal"),
    ("FT-2048", "Recycle flow", "96.3", "m³/h", "150", "Normal"),
    ("TT-2049", "Lube oil temperature", "52.7", "°C", "65", "Normal"),
    ("AT-2047", "H₂S analyser", "—", "ppm", "10", "No data"),
];

pub(super) fn mount(grid: &mut GridBuilder<'_>, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let selected = FieldKey("cells.selection");
    let pending = FieldKey("cells.vibration.limit");
    {
        let mut model = shared.lock().expect("cell sample inputs");
        model.register(selected, Group::Anatomy, Value::Choice(2), Rule::Choice(10));
        if !model.fields.contains_key(&pending) {
            model.register(
                pending,
                Group::Anatomy,
                Value::Number(4.0),
                Rule::Number {
                    min:      0.0,
                    max:      10.0,
                    decimals: 2,
                },
            );
            model.set_value(pending, Value::Number(4.5)).expect("authored pending sample");
        }
    }

    let mut table = pane(grid, rect(0.0, 712.0, 660.0, 304.0), Surface::Pane);
    ui::header(&mut table, 0.0, 660.0, "Table cells", "");
    let widths = [24.0, 86.0, 184.0, 90.0, 54.0, 80.0, 142.0];
    let mut x = [0.0; 7];
    for column in 1..7 {
        x[column] = x[column - 1] + widths[column - 1];
    }

    let mut heading = pane(&mut table, rect(0.0, 30.0, 660.0, 26.0), Surface::Band);
    for (column, title) in ["", "Tag", "Description", "Value", "Unit", "Limit", "State"].into_iter().enumerate() {
        ui::muted(&mut heading, rect(x[column] + 6.0, 0.0, widths[column] - 8.0, 26.0), title);
    }

    heading.finish();
    let mut fields = Fields {
        shared,
        actions,
        ui,
        group: Group::Anatomy,
    };
    for (index, (tag, description, value, unit, limit, state)) in ROWS.into_iter().enumerate() {
        let mut row = pane(&mut table, rect(0.0, 56.0 + index as f32 * 24.0, 660.0, 24.0), if index % 2 == 0 { Surface::TableRow } else { Surface::TableEven });
        let sender = actions.clone();
        let check = row.add(
            rect(4.0, 0.0, 20.0, 24.0),
            Fit::Fill,
            Checkbox::checked(index == 2).on_toggle_changed(move |checked| sender(Command::Value(selected, Value::Choice(if checked { index } else { 9 })))),
        );
        row.add(
            rect(x[1], 0.0, widths[1], 24.0),
            Fit::Fill,
            Button::with_text(tag)
                .with_inline_chrome()
                .with_caption_alignment(halcyon::core::paragraph::TextAlign::Left)
                .on_click(click(actions, Command::Value(selected, Value::Choice(index)))),
        );
        ui::label(&mut row, rect(x[2] + 6.0, 0.0, widths[2] - 12.0, 24.0), description);
        if index == 4 {
            fields.row_number(&mut row, rect(x[3], 0.0, widths[3], 24.0), "cells.level.value", 41.0, 0.0, 100.0, 1);
            let input = fields.row_number(&mut row, rect(x[5], 0.0, widths[5], 24.0), "cells.level.limit", 75.0, 0.0, 100.0, 1);
            row.tree
                .update_widget(&input, |field, _| {
                    field.set_start_captured(true);
                    field.set_select_all_on_capture(true);
                })
                .expect("ordinary initial cell capture");
        } else {
            let mut label = EndLabel::new(value);
            label.muted = index == 8;
            label.solid = match index {
                2 => Some(Tone::Warning),
                3 => Some(Tone::Error),
                _ => None,
            };
            row.add(rect(x[3], 0.0, widths[3], 24.0), Fit::Fill, label);
            if index == 5 {
                let input = fields.row_number(&mut row, rect(x[5], 0.0, widths[5], 24.0), pending.0, 4.5, 0.0, 10.0, 2);
                super::super::super::presentation::field_tone(fields.ui, input, move |model| model.fields[&pending].dirty().then_some(Tone::Pending));
            } else {
                let mut limit = EndLabel::new(limit);
                limit.muted = index == 8;
                row.add(rect(x[5], 0.0, widths[5], 24.0), Fit::Fill, limit);
            }
        }

        ui::muted(&mut row, rect(x[4] + 6.0, 0.0, widths[4] - 12.0, 24.0), unit);
        ui::muted(&mut row, rect(x[6] + 8.0, 0.0, widths[6] - 16.0, 24.0), state);
        for &start in x.iter().skip(1) {
            row.seam(start, 0.0, 1.0, 24.0);
        }

        row.seam(0.0, 23.0, 660.0, 1.0);
        let row = row.finish();
        fields.ui.projections.push(Box::new(move |tree, model| {
            let active = model.fields[&selected].value.choice() == index;
            tree.update_widget(&row, |row, effects| {
                if row.selected != active {
                    row.selected = active;
                    row.surface(if active {
                        Surface::Selected
                    } else if index % 2 == 0 {
                        Surface::TableRow
                    } else {
                        Surface::TableEven
                    });
                    effects.invalidate_paint();
                }
            })
            .expect("sample row selection");
            tree.update_widget(&check, |check, effects| {
                if check.is_checked() != active {
                    check.set_checked(active);
                    effects.invalidate_paint();
                }
            })
            .expect("sample row check");
        }));
    }

    ui::muted(&mut table, rect(12.0, 278.0, 636.0, 24.0), "Hover · selected · out of limit · editing · pending · no data");
    table.finish();
}
