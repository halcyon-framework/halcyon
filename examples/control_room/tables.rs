//! Small authored tables use the same validated field drafts as their surrounding forms.

use super::{
    layout::{Fit, GridBuilder},
    model::{FieldKey, Shared, Value},
};
use halcyon::{
    core::{
        composition::{list_view, mount},
        layout::FlexParams,
    },
    widgets::{
        list_view::ListView,
        tabular_view::{
            column::ColumnId,
            data_adapter::{CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource, ValueState},
            row::RowId,
        },
    },
};
use std::collections::HashMap;

mod paint;

#[derive(Clone)]
pub(super) enum Entry {
    Text(String),
    Number(f64),
    Field(FieldKey),
    GoalLimit { limit: FieldKey, at_least: bool },
    GoalCurrent { current: FieldKey, limit: FieldKey, at_least: bool },
    GoalResult { current: FieldKey, limit: FieldKey, at_least: bool },
}

impl From<&str> for Entry {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

pub(super) struct FieldSource {
    model:    Shared,
    rows:     Vec<RowId>,
    cells:    Vec<Vec<Entry>>,
    columns:  HashMap<ColumnId, usize>,
    revision: u64,
}

impl DataSource for FieldSource {
    fn extent(&self) -> halcyon::widgets::tabular_view::data_adapter::Extent {
        halcyon::widgets::tabular_view::data_adapter::Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> halcyon::widgets::tabular_view::data_adapter::UniverseMode {
        halcyon::widgets::tabular_view::data_adapter::UniverseMode::Snapshot
    }

    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(index) = self.columns.get(&column) else { return ValueState::Missing };
        let Some(entry) = row
            .raw()
            .checked_sub(1)
            .and_then(|id| self.cells.get(id as usize))
            .and_then(|row| row.get(*index))
        else {
            return ValueState::Missing;
        };
        let value = match entry {
            Entry::Text(text) => CellValue::String(text.clone()),
            Entry::Number(value) => CellValue::Float(*value),
            Entry::GoalCurrent { current, limit, at_least } => {
                let model = self.model.lock().expect("goal current");
                let value = model.fields[current].value.number();
                let limit = model.fields[limit].value.number();
                let met = if *at_least { value >= limit } else { value <= limit };
                CellValue::String(format!("{}{value:.1} Gy", if met { "" } else { "▲ " }))
            }

            Entry::GoalLimit { limit, at_least } => {
                let value = self.model.lock().expect("goal limit").fields[limit].value.number();
                CellValue::String(format!("{} {value:.2} Gy", if *at_least { "≥" } else { "≤" }))
            }

            Entry::Field(key) => {
                let model = self.model.lock().expect("field table model");
                match &model.fields[key].value {
                    Value::Text(value) => CellValue::String(value.clone()),
                    Value::Number(value) => CellValue::Float(*value),
                    Value::Flag(value) => CellValue::Bool(*value),
                    Value::Choice(value) => CellValue::Int(*value as i64),
                }
            }

            Entry::GoalResult { current, limit, at_least } => {
                let model = self.model.lock().expect("goal result model");
                let value = model.fields[current].value.number();
                let limit = model.fields[limit].value.number();
                CellValue::String(if if *at_least { value >= limit } else { value <= limit } { "Met" } else { "Not met" }.into())
            }
        };
        ValueState::Ready(value)
    }

    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        let editable = self
            .columns
            .get(&column)
            .and_then(|index| {
                row.raw()
                    .checked_sub(1)
                    .and_then(|id| self.cells.get(id as usize))
                    .and_then(|row| row.get(*index))
            })
            .is_some_and(|entry| matches!(entry, Entry::Field(_) | Entry::GoalCurrent { .. }));
        CellCapabilities {
            visible: true,
            readable: true,
            editable,
            committable: editable,
            redacted: false,
        }
    }

    fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        let Some(entry) = self.columns.get(&column).and_then(|index| {
            row.raw()
                .checked_sub(1)
                .and_then(|id| self.cells.get(id as usize))
                .and_then(|row| row.get(*index))
        }) else {
            return false;
        };
        let key = match entry {
            Entry::Field(key) | Entry::GoalCurrent { current: key, .. } => key,
            _ => return false,
        };
        let mut model = self.model.lock().expect("field table model");
        let result = match value {
            CellValue::String(text) => model.edit_text(*key, text),
            CellValue::Float(value) => model.set_value(*key, Value::Number(value)),
            CellValue::Int(value) => model.set_value(*key, Value::Number(value as f64)),
            CellValue::Bool(value) => model.set_value(*key, Value::Flag(value)),
            _ => return false,
        };
        match result {
            Ok(_) => true,
            Err(error) => {
                model.error = Some(error);
                model.changed();
                false
            }
        }
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        let model = self.model.lock().expect("field table model");
        if self.revision == model.revision {
            return Vec::new();
        }

        self.revision = model.revision;
        vec![DataInvalidationEvent::CellsInvalidated {
            rows:    self.rows.clone(),
            columns: ColumnInvalidationScope::All,
        }]
    }
}

pub(super) fn mount_table(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, model: &Shared, columns: &[(&str, f32)], cells: Vec<Vec<Entry>>) {
    mount_cells(grid, bounds, model, columns, cells, None);
}

pub(super) fn mount_goals(grid: &mut GridBuilder<'_>, bounds: halcyon::core::math::RectF, model: &Shared, cells: Vec<Vec<Entry>>, ui: &mut super::ui::Ui) {
    mount_cells(
        grid,
        bounds,
        model,
        &[
            ("Pri", 42.0),
            ("Structure", 165.0),
            ("Goal", 115.0),
            ("Limit", 150.0),
            ("Current", 150.0),
            ("Result", 164.0),
        ],
        cells,
        Some(ui),
    );
}

fn mount_cells(
    grid: &mut GridBuilder<'_>,
    bounds: halcyon::core::math::RectF,
    model: &Shared,
    columns: &[(&str, f32)],
    cells: Vec<Vec<Entry>>,
    ui: Option<&mut super::ui::Ui>,
) {
    let entries = cells.clone();
    let rows = (1..=cells.len()).map(|id| RowId::from_raw(id as u64)).collect();
    let mut list = ListView::new(FieldSource {
        model: model.clone(),
        rows,
        cells,
        columns: HashMap::new(),
        revision: 0,
    });
    let mut ids = Vec::new();
    for (index, (caption, width)) in columns.iter().enumerate() {
        let id = list.add_column(caption, *width);
        ids.push(id);
        list.adapter_mut().source_mut().columns.insert(id, index);
    }

    let facts = std::rc::Rc::new(std::cell::RefCell::new(paint::Facts::new(&entries, &ids)));
    facts.borrow_mut().project(&model.lock().expect("initial table facts"));
    list.set_cell_painter(Box::new(paint::Painter::new(facts.clone())));
    list.finalize_config();
    let parent = grid.reserve(bounds, Fit::Fill);
    let mounted = mount(grid.tree, parent, list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0)).capture())
        .expect("ordinary table assembly");
    if let Some(ui) = ui {
        let mut revision = 0;
        ui.projections.push(Box::new(move |tree, model| {
            if revision != model.revision {
                facts.borrow_mut().project(model);
                tree.update_widget(mounted.handle(), |table, effects| {
                    table.refresh_visible_cells();
                    effects.invalidate_paint();
                })
                .expect("worksheet values");
                let body = mounted.body_node(tree).expect("worksheet body");
                tree.mark_layout_dirty(body);
                revision = model.revision;
            }
        }));
    }
}
