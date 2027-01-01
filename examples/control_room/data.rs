//! Public table and inspector adapters; logical point identity is independent of row position.

mod events;
pub(super) mod paint;
#[cfg(test)]
#[path = "data/tests.rs"]
mod point_table_tests;
pub(super) use events::mount_events;

use std::collections::HashMap;

use halcyon::{
    engines::cell_source::{Cell, CellSource, PropertyValue, RowArchetype},
    widgets::{
        list_view::ListView,
        property_editor::{PropertyDataSource, PropertyNode, PropertyNodeKind},
        tabular_view::{
            column::ColumnId,
            data_adapter::{
                CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource, OrderRevision, TextCellEdit, TextCellEditorSpec,
                ValueState,
            },
            row::RowId,
        },
    },
};

use super::{
    commands::{Actions, Command, NumericKey, NumericOrigin},
    model::{Edit, InspectorProperty, MODES, Point, PointField, PointId, Shared},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PointColumn {
    Selected,
    Tag,
    Description,
    Value,
    Unit,
    Low,
    High,
    Mode,
    Setpoint,
    Range,
    Trend,
    Io,
    Updated,
    Quality,
}

impl PointColumn {
    pub const ALL: [(Self, &'static str, f32); 14] = [
        (Self::Selected, "", 30.0),
        (Self::Tag, "Tag", 97.0),
        (Self::Description, "Description", 179.0),
        (Self::Value, "Value", 90.0),
        (Self::Unit, "Unit", 57.0),
        (Self::Low, "Low limit", 88.0),
        (Self::High, "High limit", 88.0),
        (Self::Mode, "Mode", 116.0),
        (Self::Setpoint, "Setpoint", 90.0),
        (Self::Range, "Range", 208.0),
        (Self::Trend, "Trend 30 min", 210.0),
        (Self::Io, "I/O", 96.0),
        (Self::Updated, "Updated", 89.0),
        (Self::Quality, "Quality", 102.0),
    ];
    fn field(self) -> Option<PointField> {
        match self {
            Self::Value => Some(PointField::Value),
            Self::Low => Some(PointField::Low),
            Self::High => Some(PointField::High),
            Self::Mode => Some(PointField::Mode),
            Self::Setpoint => Some(PointField::Setpoint),
            _ => None,
        }
    }
}

pub(super) struct PointSource {
    pub model:             Shared,
    pub columns:           HashMap<ColumnId, PointColumn>,
    rows:                  Vec<RowId>,
    revision:              u64,
    order_revision:        u64,
    indices:               HashMap<RowId, (usize, usize)>,
    point_order:           Vec<PointId>,
    eligibility:           Vec<(PointId, bool, bool)>,
    selection:             Option<PointId>,
    pub geometry_revision: u64,
}

impl PointSource {
    pub fn new(model: Shared) -> Self {
        let state = model.lock().expect("point model");
        let rows: Vec<_> = state.visible_points().into_iter().map(|id| RowId::from_raw(id.0)).collect();
        let point_order: Vec<_> = state.points.iter().map(|point| point.id).collect();
        let point_indices: HashMap<_, _> = point_order.iter().enumerate().map(|(index, id)| (id.0, index)).collect();
        let indices = rows.iter().enumerate().map(|(index, id)| (*id, (index, point_indices[&id.raw()]))).collect();
        let eligibility = state.points.iter().map(|point| (point.id, point.available, point.has_setpoint())).collect();
        let revision = state.data_revision;
        let selection = state.selected_point;
        drop(state);
        Self {
            model,
            rows,
            columns: HashMap::new(),
            revision,
            order_revision: 1,
            indices,
            point_order,
            eligibility,
            selection,
            geometry_revision: 1,
        }
    }

    fn value(point: &Point, column: PointColumn) -> CellValue {
        match column {
            PointColumn::Selected => CellValue::Bool(false),
            PointColumn::Tag => CellValue::String(point.tag.clone()),
            PointColumn::Description => CellValue::String(point.description.clone()),
            PointColumn::Unit => CellValue::String(point.unit.to_owned()),
            PointColumn::Value if !point.available => CellValue::Null,
            PointColumn::Value => CellValue::Float(point.number(PointField::Value)),
            PointColumn::Low => CellValue::Float(point.number(PointField::Low)),
            PointColumn::High => CellValue::Float(point.number(PointField::High)),
            PointColumn::Setpoint if !point.has_setpoint() => CellValue::Null,
            PointColumn::Setpoint => CellValue::Float(point.number(PointField::Setpoint)),
            PointColumn::Mode => CellValue::String(point.mode().to_owned()),
            PointColumn::Range | PointColumn::Trend => CellValue::Null,
            PointColumn::Io => CellValue::String(format!("AI-{:02}.{:02}", (point.id.0 - 1) / 8 + 1, (point.id.0 - 1) % 8 + 1)),
            PointColumn::Updated => CellValue::String("12:55:00".into()),
            PointColumn::Quality => CellValue::String(
                if !point.available {
                    "No data"
                } else if point.alarm() {
                    match (point.value < point.low, point.acknowledged) {
                        (true, true) => "Ack · low",
                        (true, false) => "Low",
                        (false, true) => "Ack · high",
                        (false, false) => "High",
                    }
                } else {
                    "Good"
                }
                .into(),
            ),
        }
    }
}

impl DataSource for PointSource {
    fn extent(&self) -> halcyon::widgets::tabular_view::data_adapter::Extent {
        halcyon::widgets::tabular_view::data_adapter::Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> halcyon::widgets::tabular_view::data_adapter::UniverseMode {
        halcyon::widgets::tabular_view::data_adapter::UniverseMode::Snapshot
    }

    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn order_revision(&self) -> OrderRevision {
        OrderRevision(self.order_revision)
    }

    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision() {
            return ValueState::Missing;
        }

        ValueState::Ready(self.indices.get(&row).map(|(index, _)| *index))
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let model = self.model.lock().expect("point model");
        if model.data_revision != self.revision {
            return ValueState::Pending;
        }
        let point = self
            .indices
            .get(&row)
            .and_then(|(_, index)| model.points.get(*index))
            .filter(|point| point.id.0 == row.raw());
        match (point, self.columns.get(&column)) {
            (Some(point), Some(PointColumn::Selected)) => ValueState::Ready(CellValue::Bool(model.selected_point == Some(point.id))),
            (Some(_), Some(PointColumn::Updated)) => {
                let time = model.telemetry.samples.back().expect("seeded telemetry").seconds as u32;
                ValueState::Ready(CellValue::String(format!("{:02}:{:02}:{:02}", time / 3600, time / 60 % 60, time % 60)))
            }

            (Some(point), Some(column)) => ValueState::Ready(Self::value(point, *column)),
            _ => ValueState::Missing,
        }
    }

    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        let model = self.model.lock().expect("point capabilities");
        let point = self
            .indices
            .get(&row)
            .and_then(|(_, index)| model.points.get(*index))
            .filter(|point| point.id.0 == row.raw());
        let exists = model.data_revision == self.revision && point.is_some() && self.columns.contains_key(&column);
        let editable = exists
            && (self.columns.get(&column) == Some(&PointColumn::Selected)
                || self
                    .columns
                    .get(&column)
                    .and_then(|column| column.field())
                    .is_some_and(|field| field != PointField::Value && (field != PointField::Setpoint || point.is_some_and(Point::has_setpoint))));
        CellCapabilities {
            visible: exists,
            readable: exists,
            editable,
            committable: editable,
            redacted: false,
        }
    }

    fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        if !self.capabilities(row, column).committable {
            return false;
        }

        if self.columns.get(&column) == Some(&PointColumn::Selected) {
            let CellValue::Bool(selected) = value else { return false };
            let mut model = self.model.lock().expect("point checkbox selection");
            return model.select_point(if selected { Some(PointId(row.raw())) } else { None }).is_ok();
        }

        let Some(field) = self.columns.get(&column).and_then(|column| column.field()) else {
            return false;
        };
        let edit = match (field, value) {
            (PointField::Mode, CellValue::String(value)) => Edit::Choice(value),
            _ => return false,
        };
        let mut model = self.model.lock().expect("point model");
        match model.edit_point(PointId(row.raw()), field, edit) {
            Ok(_) => true,
            Err(error) => {
                model.error = Some(error);
                model.changed();
                false
            }
        }
    }

    fn text_cell_editor(&self, row: RowId, column: ColumnId) -> Option<TextCellEditorSpec> {
        let field = match self.columns.get(&column)? {
            PointColumn::Low => PointField::Low,
            PointColumn::High => PointField::High,
            PointColumn::Setpoint => PointField::Setpoint,
            _ => return None,
        };
        let model = self.model.lock().expect("point raw projection");
        if model.data_revision != self.revision {
            return None;
        }
        let point = model.points.get(self.indices.get(&row)?.1).filter(|point| point.id.0 == row.raw())?;
        if field == PointField::Setpoint && !point.has_setpoint() {
            return None;
        }

        let property = InspectorProperty::Point(field);
        let key = NumericKey { point: point.id, property };
        Some(TextCellEditorSpec {
            text:                  model.inspector_text_for_point(point, property),
            alignment:             halcyon::core::paragraph::TextAlign::Right,
            max_len_bytes:         Some(128),
            select_all_on_capture: true,
            validation:            if model.numeric_error(key).is_some() {
                halcyon::core::theme::ControlValidationState::Error
            } else {
                halcyon::core::theme::ControlValidationState::Neutral
            },
            pending:               model.numeric_pending_for_point(point, property),
            initial_focus:         model.page == super::model::Page::Console && point.id == PointId(11) && field == PointField::Low,
        })
    }

    fn text_cell_input_mode(&self, _row: RowId, column: ColumnId) -> halcyon::core::text_edit_policy::TextInputMode {
        match self.columns.get(&column) {
            Some(PointColumn::Low | PointColumn::High | PointColumn::Setpoint) => halcyon::core::text_edit_policy::TextInputMode::Decimal,
            _ => halcyon::core::text_edit_policy::TextInputMode::Text,
        }
    }

    fn edit_text_cell(&mut self, row: RowId, column: ColumnId, edit: TextCellEdit) -> bool {
        if !self.capabilities(row, column).committable {
            return false;
        }
        let field = match self.columns.get(&column) {
            Some(PointColumn::Low) => PointField::Low,
            Some(PointColumn::High) => PointField::High,
            Some(PointColumn::Setpoint) => PointField::Setpoint,
            _ => return false,
        };
        let mut model = self.model.lock().expect("qualified point raw edit");
        let key = NumericKey {
            point:    PointId(row.raw()),
            property: InspectorProperty::Point(field),
        };
        match edit {
            TextCellEdit::Change(raw) => model.input_numeric(key, NumericOrigin::PointRow, raw),
            TextCellEdit::Submit(raw) => model.submit_numeric(key, NumericOrigin::PointRow, raw),
            TextCellEdit::Cancel => model.cancel_numeric(key, NumericOrigin::PointRow),
        }
        .is_ok()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        let model = self.model.lock().expect("point model");
        if self.revision == model.data_revision {
            return Vec::new();
        }

        self.revision = model.data_revision;
        let rows: Vec<_> = model.visible_points().into_iter().map(|id| RowId::from_raw(id.0)).collect();
        let point_order: Vec<_> = model.points.iter().map(|point| point.id).collect();
        let eligibility: Vec<_> = model.points.iter().map(|point| (point.id, point.available, point.has_setpoint())).collect();
        if rows != self.rows || eligibility != self.eligibility || self.selection != model.selected_point {
            self.geometry_revision += 1;
            self.eligibility = eligibility;
            self.selection = model.selected_point;
        }
        if rows != self.rows || point_order != self.point_order {
            let point_indices: HashMap<_, _> = point_order.iter().enumerate().map(|(index, id)| (id.0, index)).collect();
            self.indices = rows.iter().enumerate().map(|(index, id)| (*id, (index, point_indices[&id.raw()]))).collect();
            self.point_order = point_order;
        }
        if rows != self.rows {
            self.rows = rows;
            self.order_revision += 1;
            return vec![DataInvalidationEvent::BaseOrderReplaced];
        }

        vec![DataInvalidationEvent::CellsInvalidated {
            rows:    self.rows.clone(),
            columns: ColumnInvalidationScope::All,
        }]
    }
}

pub(super) fn point_table(model: &Shared, actions: &Actions, ui: &mut super::ui::Ui) -> ListView<PointSource> {
    use halcyon::widgets::tabular_view::{Column, ColumnScrollDomain};
    let mut list = ListView::new(PointSource::new(model.clone()));
    assert!(list.set_intent_policy(halcyon::widgets::tabular_view::intent_policy::TabularIntentPolicy::single()));
    for (column, title, width) in PointColumn::ALL {
        let id = if matches!(column, PointColumn::Selected | PointColumn::Tag) {
            list.add_column_raw(
                title,
                Column::new(width)
                    .with_scroll_domain(ColumnScrollDomain::PinnedLeft)
                    .with_resizable(column != PointColumn::Selected),
            )
        } else if column == PointColumn::Trend {
            list.add_column_raw(title, Column::new(width).with_min_width(width).with_flex(1.0))
        } else {
            list.add_column(title, width)
        };
        list.adapter_mut().source_mut().columns.insert(id, column);
        if column == PointColumn::Mode {
            list.set_column_combo_options(id, MODES.map(|text| (text.into(), text.into())).to_vec());
        }
    }

    let actions = actions.clone();
    list.set_focused_row_callback(move |row| actions(Command::SelectPoint(row.map(|row| PointId(row.raw())))));
    let columns = list.adapter_mut().source_mut().columns.clone();
    ui.columns = PointColumn::ALL
        .iter()
        .filter(|(kind, _, _)| !matches!(kind, PointColumn::Selected | PointColumn::Tag))
        .filter_map(|(kind, title, _)| columns.iter().find(|(_, column)| *column == kind).map(|(id, _)| (*id, (*title).to_owned())))
        .collect();
    let cache = std::rc::Rc::new(std::cell::RefCell::new(paint::Prepared::new(&model.lock().expect("point paint preparation"))));
    ui.point_presentations = Some(cache.clone());
    list.set_cell_painter(Box::new(paint::PointPainter {
        columns,
        prepared: cache.clone(),
    }));
    ui.projections.push(Box::new(move |_, model| {
        cache.borrow_mut().update(model);
    }));
    list.set_footer_height(0.0);
    list.set_subject_row(model.lock().expect("initial point subject").selected_point.map(|id| RowId::from_raw(id.0)));
    list.finalize_config();
    list
}

pub(super) fn bind_point_table(ui: &mut super::ui::Ui, mount: halcyon::core::composition::ListViewMount<PointSource>) {
    let mount = std::rc::Rc::new(mount);
    ui.point_table = Some(mount.clone());
    let mut revision = None;
    let mut geometry = 0;
    ui.projections.push(Box::new(move |tree, model| {
        if revision == Some(model.data_revision) {
            return;
        }

        let layout = tree
            .update_widget(mount.handle(), |list, effects| {
                list.refresh_visible_cells();
                list.set_subject_row(model.selected_point.map(|id| RowId::from_raw(id.0)));
                let next = list.adapter_mut().source().geometry_revision;
                let layout = geometry != next;
                if layout {
                    effects.invalidate_layout();
                    geometry = next;
                }
                layout
            })
            .expect("ordinary point ListView refresh");
        let body = mount.body_node(tree).expect("current point ListView body");
        tree.mark_paint_dirty(body);
        if layout {
            tree.mark_layout_dirty(body);
        }
        revision = Some(model.data_revision);
    }));
}

/// Each inspector owns a stable subject. A stale commit can never target a newly selected row.
pub(super) struct InspectorSource {
    pub model:        Shared,
    pub subject:      Option<PointId>,
    pub value_column: Option<ColumnId>,
    pub tab:          usize,
    pub filter:       String,
}

impl InspectorSource {
    fn point_field(row: u64) -> Option<PointField> {
        match row {
            103 => Some(PointField::Value),
            202 => Some(PointField::Mode),
            203 => Some(PointField::Setpoint),
            301 => Some(PointField::Low),
            302 => Some(PointField::High),
            _ => None,
        }
    }
}

impl CellSource for InspectorSource {
    fn cell(&self, row: u64, column: ColumnId) -> Option<Cell> {
        if Some(column) != self.value_column {
            return None;
        }

        let model = self.model.lock().expect("inspector model");
        if model.selected_point != self.subject {
            return None;
        }

        let point = model.point(self.subject?)?;
        if row == 203 && !point.has_setpoint() {
            return Some(Cell::read_only(PropertyValue::String("—".into())));
        }

        if row >= 10_000 {
            let event = model.events.iter().find(|event| event.id == row - 10_000)?;
            return Some(Cell::read_only(PropertyValue::String(format!(
                "{:02}:{:02}:{:02} · {}",
                event.seconds / 3600,
                event.seconds / 60 % 60,
                event.seconds % 60,
                event.message
            ))));
        }

        let value = match row {
            101 => PropertyValue::String(point.tag.clone()),
            102 => PropertyValue::String(point.description.clone()),
            103 => PropertyValue::Float(point.number(PointField::Value)),
            104 => PropertyValue::String(point.unit.to_owned()),
            201 => PropertyValue::String("Flow controller".into()),
            202 => PropertyValue::Choice {
                selected: MODES.iter().position(|mode| *mode == point.mode()).expect("admitted point mode"),
                options:  MODES.map(str::to_owned).to_vec(),
            },
            203 => PropertyValue::Float(point.number(PointField::Setpoint)),
            204 => PropertyValue::String("Remote".into()),
            301 => PropertyValue::Float(point.number(PointField::Low)),
            302 => PropertyValue::Float(point.number(PointField::High)),
            303 => PropertyValue::Bool(true),
            304 => PropertyValue::String("P2 · warning".into()),
            401 => PropertyValue::Float(0.0),
            402 => PropertyValue::Float(100.0),
            403 => PropertyValue::String("Linear".into()),
            501 => PropertyValue::Float(1.5),
            502 => PropertyValue::Float(144.0),
            601 => PropertyValue::Float(1_250_400.0),
            _ => return None,
        };
        Some(if Self::point_field(row).is_some() { Cell::new(value, true) } else { Cell::read_only(value) })
    }

    fn row_archetype(&self, row: u64) -> RowArchetype {
        if [100, 200, 300, 400, 500, 600, 700, 800, 9000].contains(&row) {
            RowArchetype::Band
        } else {
            RowArchetype::Data
        }
    }

    fn commit_cell(&mut self, row: u64, column: ColumnId, value: PropertyValue) -> bool {
        if Some(column) != self.value_column {
            return false;
        }

        let Some(field) = Self::point_field(row) else { return false };
        let edit = match value {
            PropertyValue::Float(value) => Edit::Number(value),
            PropertyValue::Integer(value) => Edit::Number(value as f64),
            PropertyValue::Choice { selected, options } => match options.get(selected) {
                Some(value) => Edit::Choice(value.clone()),
                None => return false,
            },
            _ => return false,
        };
        let mut model = self.model.lock().expect("inspector model");
        let Some(subject) = self.subject else { return false };
        if model.selected_point != Some(subject) {
            return false;
        }

        match model.edit_point(subject, field, edit) {
            Ok(_) => true,
            Err(error) => {
                model.error = Some(error);
                model.changed();
                false
            }
        }
    }

    fn validate(&self, row: u64, _: ColumnId, value: &PropertyValue) -> Result<(), String> {
        let model = self.model.lock().expect("inspector model");
        if model.selected_point != self.subject {
            return Err("The inspected selection changed".into());
        }

        let mut candidate = self.subject.and_then(|id| model.point(id)).ok_or("The inspected point was removed")?.clone();
        let field = Self::point_field(row).ok_or("This property is read-only")?;
        let edit = match value {
            PropertyValue::Float(value) => Edit::Number(*value),
            PropertyValue::Integer(value) => Edit::Number(*value as f64),
            PropertyValue::Choice { selected, options } => Edit::Choice(options.get(*selected).ok_or("Choose an offered mode")?.clone()),
            _ => return Err("This property requires its declared numeric or choice value".into()),
        };
        candidate.stage(field, edit)?;
        candidate.validate()
    }

    fn revision(&self) -> u64 {
        self.model.lock().expect("inspector model").revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_room_actual_table_and_inspector_adapters_share_drafts_and_refuse_stale_subjects() {
        let model = super::super::model::Model::shared(super::super::model::Page::Console);
        let column = halcyon::widgets::tabular_view::Column::new(100.0).id;
        let mut table = PointSource::new(model.clone());
        table.columns.insert(column, PointColumn::Setpoint);
        assert!(table.edit_text_cell(RowId::from_raw(6), column, TextCellEdit::Submit("420".into())));
        table.drain_invalidation_events();
        let mut inspector = InspectorSource {
            model:        model.clone(),
            subject:      Some(PointId(6)),
            value_column: Some(column),
            tab:          0,
            filter:       String::new(),
        };
        assert!(CellSource::validate(&inspector, 203, column, &PropertyValue::Float(425.0)).is_ok());
        assert!(CellSource::commit_cell(&mut inspector, 203, column, PropertyValue::Float(425.0)));
        table.drain_invalidation_events();
        assert!(matches!(table.read_cell(RowId::from_raw(6), column), ValueState::Ready(CellValue::Float(425.0))));
        let before = model.lock().unwrap().point(PointId(6)).unwrap().number(PointField::Low);
        assert!(!CellSource::commit_cell(&mut inspector, 301, column, PropertyValue::Float(500.0)));
        assert_eq!(model.lock().unwrap().point(PointId(6)).unwrap().number(PointField::Low), before);
        let monitor = RowId::from_raw(3);
        assert!(matches!(table.read_cell(monitor, column), ValueState::Ready(CellValue::Null)));
        assert!(!table.capabilities(monitor, column).editable);
        assert!(!DataSource::commit_cell(&mut table, monitor, column, CellValue::Float(80.0)));
        model.lock().unwrap().select_point(Some(PointId(3))).unwrap();
        let monitor_inspector = InspectorSource {
            model:        model.clone(),
            subject:      Some(PointId(3)),
            value_column: Some(column),
            tab:          0,
            filter:       String::new(),
        };
        let cell = CellSource::cell(&monitor_inspector, 203, column).unwrap();
        assert!(!cell.editable);
        assert!(matches!(cell.value, PropertyValue::String(ref value) if value == "—"));
        assert!(CellSource::validate(&monitor_inspector, 203, column, &PropertyValue::Float(80.0)).is_err());
        model
            .lock()
            .unwrap()
            .edit_point(PointId(3), PointField::Mode, Edit::Choice("Auto".into()))
            .unwrap();
        table.drain_invalidation_events();
        assert!(table.capabilities(monitor, column).editable);
        assert!(matches!(table.read_cell(monitor, column), ValueState::Ready(CellValue::Float(78.2))));
        model.lock().unwrap().select_point(Some(PointId(2))).unwrap();
        assert!(CellSource::validate(&inspector, 203, column, &PropertyValue::Float(430.0)).is_err());
        assert!(!CellSource::commit_cell(&mut inspector, 203, column, PropertyValue::Float(430.0)));
        assert_eq!(model.lock().unwrap().point(PointId(6)).unwrap().number(PointField::Setpoint), 425.0);
        model.lock().unwrap().remove_point(PointId(6)).unwrap();
        table.drain_invalidation_events();
        assert!(!DataSource::commit_cell(&mut table, RowId::from_raw(6), column, CellValue::Float(410.0)));
    }
}

impl PropertyDataSource for InspectorSource {
    fn nodes(&self) -> Vec<PropertyNode> {
        let model = self.model.lock().expect("inspector topology");
        let Some(point) = self.subject.and_then(|id| model.point(id)) else {
            return Vec::new();
        };
        if self.tab == 2 {
            let mut nodes = vec![PropertyNode {
                node_id:   9000,
                label:     "History".into(),
                parent_id: None,
                kind:      PropertyNodeKind::Section,
            }];
            nodes.extend(
                model
                    .events
                    .iter()
                    .filter(|event| event.source == point.tag || event.source == "Points" || event.source == "Control Room")
                    .filter(|event| self.filter.is_empty() || event.message.to_lowercase().contains(&self.filter))
                    .map(|event| PropertyNode {
                        node_id:   10_000 + event.id,
                        label:     event.source.clone(),
                        parent_id: Some(9000),
                        kind:      PropertyNodeKind::Data,
                    }),
            );
            return nodes;
        }

        let sections: &[(u64, &str, &[&str])] = &[
            (100, "General", &["Tag", "Description", "Value", "Unit"]),
            (200, "Control", &["Type", "Mode", "Setpoint", "Source"]),
            (300, "Limits", &["Low limit", "High limit", "Enabled", "Priority"]),
            (400, "Scaling", &["Input low", "Input high", "Characteristic"]),
            (500, "Tuning", &["Proportional", "Integral"]),
            (600, "Totaliser", &["Volume"]),
            (700, "Calibration", &[]),
            (800, "Maintenance", &[]),
        ];
        let mut nodes = Vec::new();
        for &(id, label, rows) in sections {
            if self.tab == 1 && id != 300 {
                continue;
            }

            let admitted: Vec<_> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| self.filter.is_empty() || row.to_lowercase().contains(&self.filter) || label.to_lowercase().contains(&self.filter))
                .collect();
            if !self.filter.is_empty() && admitted.is_empty() {
                continue;
            }

            nodes.push(PropertyNode {
                node_id:   id,
                label:     label.into(),
                parent_id: None,
                kind:      PropertyNodeKind::Section,
            });
            for (index, label) in admitted {
                nodes.push(PropertyNode {
                    node_id:   id + index as u64 + 1,
                    label:     (*label).into(),
                    parent_id: Some(id),
                    kind:      PropertyNodeKind::Data,
                });
            }
        }

        nodes
    }
}
