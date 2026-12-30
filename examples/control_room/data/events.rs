//! Stable, bounded event rows projected from the same local sample history.

use super::super::{
    layout::{Fit, GridBuilder},
    model::Shared,
};
use halcyon::{
    core::{
        composition::{list_view, mount},
        layout::FlexParams,
        math::RectF,
    },
    widgets::{
        list_view::ListView,
        tabular_view::{
            column::{Column, ColumnId},
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, OrderRevision, UniverseMode, ValueState},
            row::RowId,
        },
    },
};
use std::collections::HashMap;

struct Events {
    model:    Shared,
    rows:     Vec<RowId>,
    columns:  HashMap<ColumnId, usize>,
    revision: u64,
}

impl DataSource for Events {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn order_revision(&self) -> OrderRevision {
        OrderRevision(self.revision)
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let model = self.model.lock().expect("event rows");
        let Some(event) = model.events.iter().find(|event| event.id == row.raw()) else {
            return ValueState::Missing;
        };
        let text = match self.columns.get(&column) {
            Some(0) => format!("{:02}:{:02}:{:02}", event.seconds / 3600, event.seconds / 60 % 60, event.seconds % 60),
            Some(1) => event.source.clone(),
            Some(2) => event.message.clone(),
            _ => return ValueState::Missing,
        };
        ValueState::Ready(CellValue::String(text))
    }

    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities {
            visible:     true,
            readable:    true,
            editable:    false,
            committable: false,
            redacted:    false,
        }
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        let model = self.model.lock().expect("event rows");
        let rows: Vec<_> = model.events.iter().map(|event| RowId::from_raw(event.id)).collect();
        if self.rows == rows {
            return Vec::new();
        }

        self.rows = rows;
        self.revision += 1;
        vec![DataInvalidationEvent::BaseOrderReplaced]
    }
}

pub(in super::super) fn mount_events(grid: &mut GridBuilder<'_>, bounds: RectF, model: &Shared) {
    let rows = model.lock().expect("event rows").events.iter().map(|event| RowId::from_raw(event.id)).collect();
    let mut list = ListView::new(Events {
        model: model.clone(),
        rows,
        columns: HashMap::new(),
        revision: 1,
    });
    for (index, (caption, width)) in [("Time", 74.0), ("Source", 80.0), ("Event", bounds.width - 154.0)].into_iter().enumerate() {
        let id = if index == 2 {
            list.add_column_raw(caption, Column::new(width).with_flex(1.0))
        } else {
            list.add_column(caption, width)
        };
        list.adapter_mut().source_mut().columns.insert(id, index);
    }

    list.finalize_config();
    let parent = grid.reserve(bounds, Fit::Fill);
    mount(grid.tree, parent, list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0))).expect("ordinary live event list");
}
