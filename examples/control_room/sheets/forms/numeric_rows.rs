//! Two bounded sample forms. Ordinary controls own input; the shared model owns drafts.

use super::*;

const ALARMS: [(&str, f64, u8, &str, &str, &str); 5] = [
    ("High-high", 72.0, 1, "alarm.hh", "alarm.hh.on", "alarm.hh.delay"),
    ("High", 68.0, 2, "alarm.h", "alarm.h.on", "alarm.h.delay"),
    ("Low", 38.0, 2, "alarm.l", "alarm.l.on", "alarm.l.delay"),
    ("Low-low", 32.0, 1, "alarm.ll", "alarm.ll.on", "alarm.ll.delay"),
    ("Deviation", 4.0, 3, "alarm.dev", "alarm.dev.on", "alarm.dev.delay"),
];

fn heading(grid: &mut GridBuilder<'_>, columns: &[(&str, f32)]) -> Vec<f32> {
    let parent = grid.reserve(rect(0.0, 0.0, columns.iter().map(|(_, width)| width).sum(), 26.0), Fit::Fill);
    let mut band = GridBuilder::new(grid.tree, parent, columns.iter().map(|(_, width)| width).sum(), 26.0, Surface::Band);
    let mut x = 0.0;
    let mut starts = Vec::new();
    for &(title, width) in columns {
        starts.push(x);
        ui::muted(&mut band, rect(x + 8.0, 0.0, width - 16.0, 26.0), title);
        x += width;
    }

    band.seam(0.0, 25.0, x, 1.0);
    band.finish();
    starts
}

fn number(f: &mut Fields<'_>, grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, key: &'static str, initial: f64, max: f64, decimals: usize) {
    let handle = f.row_number(grid, bounds, key, initial, 0.0, max, decimals);
    tone(f.ui, handle, key);
}

fn tone(ui: &mut Ui, handle: halcyon::core::widget_tree::WidgetHandle<halcyon::widgets::text_field::TextField>, key: &'static str) {
    super::super::super::presentation::field_tone(ui, handle, move |model| {
        let field = &model.fields[&FieldKey(key)];
        if field.error.is_some() {
            Some(super::super::super::presentation::Tone::Error)
        } else if field.dirty() {
            Some(super::super::super::presentation::Tone::Pending)
        } else {
            None
        }
    });
}

pub(super) fn alarms(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, f: &mut Fields<'_>) {
    let parent = grid.reserve(bounds, Fit::Fill);
    let mut rows = GridBuilder::new(grid.tree, parent, bounds.width, bounds.height, Surface::Pane);
    let columns = [("Limit", 126.0), ("On", 32.0), ("Value bar", 134.0), ("Priority", 134.0), ("Delay s", 110.0)];
    let x = heading(&mut rows, &columns);
    for (index, &(name, value, priority, key, enabled, delay)) in ALARMS.iter().enumerate() {
        let y = 26.0 + index as f32 * 24.0;
        ui::label(&mut rows, rect(x[0] + 8.0, y, columns[0].1 - 16.0, 24.0), name);
        f.row_check(&mut rows, rect(x[1] + 4.0, y, 24.0, 24.0), enabled, index != 4);
        number(f, &mut rows, rect(x[2], y, columns[2].1 - 28.0, 24.0), key, value, 100.0, 1);
        ui::muted(&mut rows, rect(x[2] + columns[2].1 - 25.0, y, 25.0, 24.0), "bar");
        rows.add(
            rect(x[3] + 4.0, y + 3.0, 18.0, 18.0),
            Fit::Center,
            halcyon::widgets::readout::PriorityBadge::new(match priority {
                1 => halcyon::widgets::readout::Priority::Critical,
                2 => halcyon::widgets::readout::Priority::Warning,
                _ => halcyon::widgets::readout::Priority::Advisory,
            }),
        );
        ui::muted(&mut rows, rect(x[3] + 24.0, y, columns[3].1 - 28.0, 24.0), ["Critical", "Warning", "Advisory"][priority as usize - 1]);
        number(f, &mut rows, rect(x[4], y, columns[4].1, 24.0), delay, [0.0, 5.0, 5.0, 0.0, 30.0][index], 3600.0, 1);
        rows.seam(0.0, y + 23.0, bounds.width, 1.0);
    }

    rows.finish();
}

pub(super) fn goals(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, f: &mut Fields<'_>) {
    // The read-only tabular projection uses these same registered fields.
    super::super::plan_tabs::goal_rows(f.shared);
    let parent = grid.reserve(bounds, Fit::Fill);
    let mut rows = GridBuilder::new(grid.tree, parent, bounds.width, bounds.height, Surface::Pane);
    let columns = [
        ("Pri", 42.0),
        ("Structure", 165.0),
        ("Goal", 115.0),
        ("Limit Gy", 150.0),
        ("Current", 150.0),
        ("Result", 164.0),
    ];
    let x = heading(&mut rows, &columns);
    for (index, goal) in super::super::super::model::GOALS.iter().enumerate() {
        let y = 26.0 + index as f32 * 24.0;
        for (column, caption) in [(0, goal.priority), (1, goal.structure), (2, goal.measure)] {
            ui::label(&mut rows, rect(x[column] + 8.0, y, columns[column].1 - 16.0, 24.0), caption);
        }

        ui::muted(&mut rows, rect(x[3] + 8.0, y, 18.0, 24.0), if goal.at_least { "≥" } else { "≤" });
        number(f, &mut rows, rect(x[3] + 26.0, y, columns[3].1 - 54.0, 24.0), goal.limit_key, goal.limit, 100.0, 2);
        ui::muted(&mut rows, rect(x[3] + columns[3].1 - 24.0, y, 24.0, 24.0), "Gy");
        let mut current = super::pane(&mut rows, rect(x[4], y, columns[4].1, 24.0), Surface::None);
        let value = current.add(rect(8.0, 0.0, columns[4].1 - 16.0, 24.0), Fit::Fill, super::super::super::presentation::EndLabel::new(""));
        f.ui.projections.push(Box::new(move |tree, model| {
            let current = model.fields[&FieldKey(goal.key)].value.number();
            let text = format!("{}{current:.1} Gy", if goal.met(model) { "" } else { "▲ " });
            tree.update_widget(&value, |value, effects| {
                if value.text != text {
                    value.text = text;
                    effects.invalidate_layout();
                }
            })
            .expect("retained read-only goal observation");
        }));
        let surface = current.finish();
        let mut previous = None;
        f.ui.projections.push(Box::new(move |tree, model| {
            let met = goal.met(model);
            if previous == Some(met) {
                return;
            }

            tree.update_widget(&surface, |surface, effects| {
                surface.surface(if met { Surface::None } else { Surface::Warning });
                effects.invalidate_paint();
            })
            .expect("retained goal result surface");
            previous = Some(met);
        }));
        let result = ui::label(&mut rows, rect(x[5] + 24.0, y, columns[5].1 - 32.0, 24.0), "");
        f.ui.dynamic(result, move |model| if goal.met(model) { "Met".into() } else { "Not met".into() });
        let marker = rows.add(
            rect(x[5] + 8.0, y + 8.0, 8.0, 8.0),
            Fit::Fill,
            halcyon::widgets::readout::StatusMarker::new(halcyon::engines::cell_source::Severity::Success),
        );
        f.ui.projections.push(Box::new(move |tree, model| {
            tree.update_widget(&marker, |marker, effects| {
                let met = goal.met(model);
                if marker.set_severity(if met {
                    halcyon::engines::cell_source::Severity::Success
                } else {
                    halcyon::engines::cell_source::Severity::Warning
                }) {
                    effects.invalidate_paint();
                }
            })
            .expect("retained sample goal marker");
        }));
        rows.seam(0.0, y + 23.0, bounds.width, 1.0);
    }

    rows.finish();
}

#[cfg(test)]
mod tests;
