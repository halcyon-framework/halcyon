//! Retained worksheet tabs share authored limits with the main form.

use super::super::{
    commands::{Actions, Command},
    compose,
    model::{FieldKey, GOALS, Group, Rule, Shared, Value},
    tables::{self, Entry},
    ui::{self, Fields, Ui},
};
use halcyon::{
    core::{
        layout::FlexParams,
        widget_tree::{NodeId, WidgetTree},
    },
    widgets::flex::SurfaceRole,
};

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
        let outer = compose::surface(tree, pages[1], FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
        let pane = compose::body(tree, outer);
        ui::rule(tree, pane, "BEAMS");
        ui::muted(tree, pane, "Fictitious worksheet angles and weights; not a delivery instruction.");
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
            tree,
            pane,
            shared,
            &[("Beam", 220.0), ("Energy", 180.0), ("Angle °", 190.0), ("Weight %", 196.0)],
            rows,
            ui,
            FlexParams::fixed(146.0),
        );
        let total = ui::label(tree, pane, "");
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
        let footer = compose::commands(tree, outer, 12.0);
        ui::button(tree, footer, "Revert", actions, Command::Revert(Group::Plan));
        ui::tone(tree, footer, "Save plan", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Plan));
    }

    {
        let outer = compose::surface(tree, pages[2], FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
        let pane = compose::body(tree, outer);
        ui::rule(tree, pane, "OPTIMISATION");
        ui::muted(tree, pane, "Edit local worksheet observations. Results compare each number with its declared limit.");
        tables::mount_goals(tree, pane, shared, goal_rows(shared), ui, FlexParams::fixed(242.0));
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Plan,
        };
        {
            let mut rows = ui::FormRows::new(tree, pane, &["Review note"]);
            rows.text(&mut fields, "Review note", "plan.goal.note", "", false);
        }
    }

    {
        let outer = compose::surface(tree, pages[3], FlexParams::new(1.0, 1.0, 1.0), SurfaceRole::WorkingSurface, None);
        let pane = compose::body(tree, outer);
        ui::rule(tree, pane, "EVALUATION");
        let summary = ui::label(tree, pane, "");
        ui.dynamic(summary, |model| {
            let met = GOALS.iter().filter(|goal| goal.met(model)).count();
            format!("{met} of {} sample goals met · {} pending worksheet changes", GOALS.len(), model.pending(Group::Plan))
        });
        ui::muted(tree, pane, "This page describes fictitious sample values only. No clinical evaluation is performed.");
        let mut fields = Fields {
            shared,
            actions,
            ui,
            group: Group::Plan,
        };
        fields.area(tree, pane, "plan.evaluation", "", 160.0);
        let footer = compose::commands(tree, outer, 12.0);
        ui::button(tree, footer, "Revert", actions, Command::Revert(Group::Plan));
        ui::tone(tree, footer, "Save plan", halcyon::core::appearance::ButtonTone::Primary, actions, Command::Apply(Group::Plan));
    }
}
