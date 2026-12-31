//! Retained worksheet tabs share authored limits with the main form.

use super::super::{
    commands::{Actions, Command},
    layout::{GridBuilder, Surface},
    model::{FieldKey, GOALS, Group, Rule, Shared, Value},
    tables::{self, Entry},
    ui::{self, Fields, Ui, rect},
};
use halcyon::core::widget_tree::{NodeId, WidgetTree};

pub(super) fn goal_rows(shared: &Shared) -> Vec<Vec<Entry>> {
    let mut model = shared.lock().expect("worksheet goals");
    GOALS
        .iter()
        .map(|goal| {
            let key = FieldKey(goal.key);
            model.register(
                key,
                Group::Plan,
                Value::Number(goal.current),
                Rule::Number {
                    min:      0.0,
                    max:      100.0,
                    decimals: 1,
                },
            );
            let limit = FieldKey(goal.limit_key);
            model.register(
                limit,
                Group::Plan,
                Value::Number(goal.limit),
                Rule::Number {
                    min:      0.0,
                    max:      100.0,
                    decimals: 2,
                },
            );
            vec![
                Entry::from(goal.priority),
                Entry::from(goal.structure),
                Entry::from(goal.measure),
                Entry::GoalLimit {
                    limit,
                    at_least: goal.at_least,
                },
                Entry::GoalCurrent {
                    current: key,
                    limit,
                    at_least: goal.at_least,
                },
                Entry::GoalResult {
                    current: key,
                    limit,
                    at_least: goal.at_least,
                },
            ]
        })
        .collect()
}

pub(super) fn mount(tree: &mut WidgetTree, pages: &[NodeId], shared: &Shared, actions: &Actions, ui: &mut Ui) {
    {
        let mut pane = GridBuilder::new(tree, pages[1], 820.0, 958.0, Surface::Pane);
        ui::rule(&mut pane, 18.0, 820.0, "BEAMS");
        ui::muted(&mut pane, rect(17.0, 48.0, 786.0, 26.0), "Fictitious worksheet angles and weights; not a delivery instruction.");
        let mut rows = Vec::new();
        for (index, key) in ["beam.weight.1", "beam.weight.2", "beam.weight.3", "beam.weight.4"].into_iter().enumerate() {
            shared.lock().expect("beam model").register(
                FieldKey(key),
                Group::Plan,
                Value::Number(25.0),
                Rule::Number {
                    min:      0.0,
                    max:      100.0,
                    decimals: 1,
                },
            );
            rows.push(vec![
                Entry::Text(format!("Beam {}", index + 1)),
                Entry::from("6 MV"),
                Entry::Number(index as f64 * 90.0),
                Entry::Field(FieldKey(key)),
            ]);
        }

        tables::mount_table(
            &mut pane,
            rect(17.0, 92.0, 786.0, 146.0),
            shared,
            &[("Beam", 220.0), ("Energy", 180.0), ("Angle °", 190.0), ("Weight %", 196.0)],
            rows,
            ui,
        );
        let total = ui::label(&mut pane, rect(17.0, 260.0, 786.0, 32.0), "");
        ui.dynamic(total, |model| {
            let total: f64 = ["beam.weight.1", "beam.weight.2", "beam.weight.3", "beam.weight.4"]
                .map(|key| model.fields[&FieldKey(key)].value.number())
                .iter()
                .sum();
            format!(
                "Total weight {total:.1} %{}",
                if (total - 100.0).abs() <= 0.01 {
                    " · ✓ Balanced"
                } else {
                    " · ▲ Adjust the weights to 100 %"
                }
            )
        });
        ui::button(&mut pane, rect(555.0, 918.0, 110.0, 26.0), "Revert", actions, Command::Revert(Group::Plan));
        ui::tone(&mut pane, rect(677.0, 918.0, 126.0, 26.0), "Save plan", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Plan));
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(tree, pages[2], 820.0, 958.0, Surface::Pane);
        ui::rule(&mut pane, 18.0, 820.0, "OPTIMISATION");
        ui::muted(&mut pane, rect(17.0, 48.0, 786.0, 26.0), "Edit local worksheet observations. Results compare each number with its declared limit.");
        tables::mount_goals(&mut pane, rect(17.0, 92.0, 786.0, 242.0), shared, goal_rows(shared), ui);
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Plan,
        };
        {
            let mut rows = ui::FormRows::in_pane(&mut pane, rect(5.0, 363.0, 810.0, 32.0), &["Review note"]);
            rows.text(&mut fields, "Review note", "plan.goal.note", "", false);
        }
        pane.finish();
    }

    {
        let mut pane = GridBuilder::new(tree, pages[3], 820.0, 958.0, Surface::Pane);
        ui::rule(&mut pane, 18.0, 820.0, "EVALUATION");
        let summary = ui::label(&mut pane, rect(17.0, 60.0, 786.0, 36.0), "");
        ui.dynamic(summary, |model| {
            let met = GOALS.iter().filter(|goal| goal.met(model)).count();
            format!("{met} of {} sample goals met · {} pending worksheet changes", GOALS.len(), model.pending(Group::Plan))
        });
        ui::muted(&mut pane, rect(17.0, 112.0, 786.0, 26.0), "This page describes fictitious sample values only. No clinical evaluation is performed.");
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Plan,
        };
        fields.area(&mut pane, rect(17.0, 166.0, 786.0, 160.0), "plan.evaluation", "");
        ui::button(&mut pane, rect(555.0, 918.0, 110.0, 26.0), "Revert", actions, Command::Revert(Group::Plan));
        ui::tone(&mut pane, rect(677.0, 918.0, 126.0, 26.0), "Save plan", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Plan));
        pane.finish();
    }
}
