//! Authored alarm and goal data use the same stock table and raw-draft adapter.

use super::{
    super::super::{
        model::{Rule, Value},
        tables::{self, Entry},
    },
    *,
};
use halcyon::widgets::{
    list_view::cell_painter::{CellCaptionInk, CellCaptionMark},
    readout::{Priority, PriorityPresentation},
};

const ALARMS: [(&str, f64, u8, &str, &str, &str); 5] = [
    ("High-high", 72.0, 1, "alarm.hh", "alarm.hh.on", "alarm.hh.delay"),
    ("High", 68.0, 2, "alarm.h", "alarm.h.on", "alarm.h.delay"),
    ("Low", 38.0, 2, "alarm.l", "alarm.l.on", "alarm.l.delay"),
    ("Low-low", 32.0, 1, "alarm.ll", "alarm.ll.on", "alarm.ll.delay"),
    ("Deviation", 4.0, 3, "alarm.dev", "alarm.dev.on", "alarm.dev.delay"),
];

pub(super) fn alarms(tree: &mut WidgetTree, parent: NodeId, f: &mut Fields<'_>) {
    {
        let mut model = f.shared.lock().expect("authored alarm fields");
        for (index, &(_, value, _, key, enabled, delay)) in ALARMS.iter().enumerate() {
            model.register(
                FieldKey(key),
                f.group,
                Value::Number(value),
                Rule::Number {
                    min:      0.0,
                    max:      100.0,
                    decimals: 1,
                },
            );
            model.register(FieldKey(enabled), f.group, Value::Flag(index != 4), Rule::Flag);
            model.register(
                FieldKey(delay),
                f.group,
                Value::Number([0.0, 5.0, 5.0, 0.0, 30.0][index]),
                Rule::Number {
                    min:      0.0,
                    max:      3600.0,
                    decimals: 1,
                },
            );
        }
    }
    let cells = ALARMS
        .iter()
        .map(|&(name, _, priority, key, enabled, delay)| {
            let (priority, caption) = match priority {
                1 => (Priority::Critical, "Critical"),
                2 => (Priority::Warning, "Warning"),
                _ => (Priority::Advisory, "Advisory"),
            };
            vec![
                Entry::from(name),
                Entry::Field(FieldKey(enabled)),
                Entry::editor(FieldKey(key), "", "bar"),
                Entry::Caption {
                    text: caption.into(),
                    ink:  CellCaptionInk::Secondary,
                    mark: Some(CellCaptionMark::Priority(PriorityPresentation::new(priority))),
                },
                Entry::editor(FieldKey(delay), "", ""),
            ]
        })
        .collect();
    tables::mount_table(
        tree,
        parent,
        f.shared,
        &[("Limit", 126.0), ("On", 32.0), ("Value bar", 134.0), ("Priority", 134.0), ("Delay s", 110.0)],
        cells,
        f.ui,
        halcyon::core::layout::FlexParams::fixed(146.0),
    );
}

pub(super) fn goals(tree: &mut WidgetTree, parent: NodeId, f: &mut Fields<'_>) {
    let mut rows = super::super::plan_tabs::goal_rows(f.shared);
    for (row, goal) in rows.iter_mut().zip(super::super::super::model::GOALS.iter()) {
        row[3] = Entry::editor(FieldKey(goal.limit_key), if goal.at_least { "≥" } else { "≤" }, "Gy");
        row[4] = Entry::GoalReading {
            current:  FieldKey(goal.key),
            limit:    FieldKey(goal.limit_key),
            at_least: goal.at_least,
        };
    }
    tables::mount_goals(tree, parent, f.shared, rows, f.ui, halcyon::core::layout::FlexParams::fixed(218.0));
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use tests::assert_sheet03_numeric_rows;
