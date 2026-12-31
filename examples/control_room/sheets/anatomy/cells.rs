//! The bounded cell-state sample is an ordinary ListView with real resident editors.

use super::{
    super::super::{
        model::{Rule, Value},
        tables::{self, Entry},
    },
    *,
};
use halcyon::widgets::list_view::cell_painter::{CellCaptionInk, ValueDirection, ValueTone};

const ROWS: [(&str, &str, &str, &str, &str, &str); 9] = [
    ("PT-2041", "Discharge pressure", "11.82", "bar", "12.50", "Normal"),
    ("FT-2042", "Export flow", "412.6", "m³/h", "480", "Normal"),
    ("TT-2043", "Bearing temperature", "86.4", "°C", "85", "High"),
    ("PT-2044", "Seal gas pressure", "3.12", "bar", "3.50", "Low-low"),
    ("LT-2045", "Scrubber level", "41.0", "%", "75.0", "Normal"),
    ("VT-2046", "Vibration DE", "2.84", "mm/s", "4.50", "Normal"),
    ("FT-2048", "Recycle flow", "96.3", "m³/h", "150", "Normal"),
    ("TT-2049", "Lube oil temperature", "52.7", "°C", "65", "Normal"),
    ("AT-2047", "H₂S analyser", "—", "ppm", "10", "No data"),
];

pub(super) fn mount(tree: &mut WidgetTree, parent: NodeId, shared: &Shared, actions: &Actions, ui: &mut Ui) {
    let selected = FieldKey("cells.selection");
    let pending = FieldKey("cells.vibration.limit");
    {
        let mut model = shared.lock().expect("cell sample fields");
        model.register(selected, Group::Anatomy, Value::Choice(2), Rule::Choice(10));
        for (key, initial, min, max, decimals) in [("cells.level.value", 41.0, 0.0, 100.0, 1), ("cells.level.limit", 75.0, 0.0, 100.0, 1)] {
            model.register(FieldKey(key), Group::Anatomy, Value::Number(initial), Rule::Number { min, max, decimals });
        }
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

    let cells = ROWS
        .into_iter()
        .enumerate()
        .map(|(index, (tag, description, value, unit, limit, state))| {
            let (direction, tone) = match index {
                2 => (ValueDirection::Above, ValueTone::Warning),
                3 => (ValueDirection::Below, ValueTone::Error),
                _ => (ValueDirection::None, ValueTone::Neutral),
            };
            let reading = if index == 4 {
                Entry::Field(FieldKey("cells.level.value"))
            } else {
                Entry::Reading {
                    value: value.parse::<f64>().ok(),
                    text: value.into(),
                    direction,
                    tone,
                    subdued: index == 8,
                }
            };
            let limit = match index {
                4 => Entry::Editor {
                    key:           FieldKey("cells.level.limit"),
                    prefix:        String::new(),
                    suffix:        String::new(),
                    initial_focus: true,
                },
                5 => Entry::Field(pending),
                _ => Entry::Reading {
                    value:     limit.parse::<f64>().ok(),
                    text:      limit.into(),
                    direction: ValueDirection::None,
                    tone:      ValueTone::Neutral,
                    subdued:   index == 8,
                },
            };
            vec![
                Entry::Selection {
                    key:    selected,
                    choice: index,
                    empty:  9,
                },
                Entry::from(tag),
                Entry::from(description),
                reading,
                Entry::Caption {
                    text: unit.into(),
                    ink:  CellCaptionInk::Secondary,
                    mark: None,
                },
                limit,
                Entry::Caption {
                    text: state.into(),
                    ink:  CellCaptionInk::Secondary,
                    mark: None,
                },
            ]
        })
        .collect();
    let panel = compose::surface(tree, parent, FlexParams::new(660.0, 1.0, 660.0), SurfaceRole::WorkingSurface, Some(SurfaceEdge::Right));
    ui::header(tree, panel, "Table cells", "");
    tables::mount_cells(
        tree,
        panel,
        shared,
        &[
            ("", 30.0),
            ("Tag", 84.0),
            ("Description", 180.0),
            ("Value", 90.0),
            ("Unit", 50.0),
            ("Limit", 80.0),
            ("State", 146.0),
        ],
        cells,
        ui,
        Some((selected, actions.clone())),
        FlexParams::new(1.0, 1.0, 1.0),
    );
    let footer = compose::padded(tree, panel, FlexParams::fixed(32.0), compose::inset(12.0, 4.0), 0.0);
    ui::muted(tree, footer, "Hover · selected · out of limit · editing · pending · no data");
}
