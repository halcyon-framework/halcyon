//! Authored tables share model drafts through the ordinary ListView adapter and CMS roles.

use super::{
    model::{FieldKey, Model, Shared, Value},
    ui::Ui,
};
use halcyon::{
    core::{
        composition::{list_view, mount},
        layout::FlexParams,
        paragraph::TextAlign,
        theme::ControlValidationState,
    },
    widgets::{
        list_view::{
            ListView,
            cell_painter::{CellCaptionInk, CellCaptionMark, ValueDirection, ValueTone},
        },
        tabular_view::{
            Column,
            column::ColumnId,
            data_adapter::{
                CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource, OrderRevision, TextAffixes, TextCellEdit,
                TextCellEditorSpec, ValueState,
            },
            row::RowId,
        },
    },
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod paint;

#[cfg(test)]
mod tests;

#[derive(Clone)]
pub(super) enum Entry {
    Text(String),
    Number(f64),
    Field(FieldKey),
    Editor {
        key:           FieldKey,
        prefix:        String,
        suffix:        String,
        initial_focus: bool,
    },
    Selection {
        key:    FieldKey,
        choice: usize,
        empty:  usize,
    },
    Caption {
        text: String,
        ink:  CellCaptionInk,
        mark: Option<CellCaptionMark>,
    },
    Reading {
        value:     Option<f64>,
        text:      String,
        direction: ValueDirection,
        tone:      ValueTone,
        subdued:   bool,
    },
    GoalLimit {
        limit:    FieldKey,
        at_least: bool,
    },
    GoalCurrent {
        current:  FieldKey,
        limit:    FieldKey,
        at_least: bool,
    },
    GoalReading {
        current:  FieldKey,
        limit:    FieldKey,
        at_least: bool,
    },
    GoalResult {
        current:  FieldKey,
        limit:    FieldKey,
        at_least: bool,
    },
}

impl From<&str> for Entry {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl Entry {
    pub fn editor(key: FieldKey, prefix: &str, suffix: &str) -> Self {
        Self::Editor {
            key,
            prefix: prefix.into(),
            suffix: suffix.into(),
            initial_focus: false,
        }
    }

    fn key(&self) -> Option<FieldKey> {
        match self {
            Self::Field(key) | Self::Editor { key, .. } | Self::Selection { key, .. } => Some(*key),
            Self::GoalCurrent { current, .. } => Some(*current),
            _ => None,
        }
    }

    fn dependencies(&self) -> [Option<FieldKey>; 2] {
        match self {
            Self::GoalLimit { limit, .. } => [Some(*limit), None],
            Self::GoalCurrent { current, limit, .. } | Self::GoalReading { current, limit, .. } | Self::GoalResult { current, limit, .. } => {
                [Some(*current), Some(*limit)]
            }
            _ => [self.key(), None],
        }
    }

    fn value(&self, model: &Model) -> Option<CellValue> {
        Some(match self {
            Self::Text(text) | Self::Caption { text, .. } => CellValue::String(text.clone()),
            Self::Number(value) => CellValue::Float(*value),
            Self::Reading { value, .. } => value.map_or(CellValue::Null, CellValue::Float),
            Self::Selection { key, choice, .. } => CellValue::Bool(model.fields.get(key)?.value.choice() == *choice),
            Self::Field(key) | Self::Editor { key, .. } => match &model.fields.get(key)?.value {
                Value::Text(value) => CellValue::String(value.clone()),
                Value::Number(value) => CellValue::Float(*value),
                Value::Flag(value) => CellValue::Bool(*value),
                Value::Choice(value) => CellValue::Int(*value as i64),
            },
            Self::GoalLimit { limit, at_least } => {
                CellValue::String(format!("{} {:.2} Gy", if *at_least { "≥" } else { "≤" }, model.fields.get(limit)?.value.number()))
            }
            Self::GoalCurrent { current, .. } | Self::GoalReading { current, .. } => CellValue::Float(model.fields.get(current)?.value.number()),
            Self::GoalResult { current, limit, at_least } => CellValue::String(
                if super::model::compare_goal(model, *current, *limit, *at_least)? == super::model::GoalComparison::Met {
                    "Met"
                } else {
                    "Not met"
                }
                .into(),
            ),
        })
    }

    fn affixes(&self) -> TextAffixes {
        match self {
            Self::Editor { prefix, suffix, .. } => TextAffixes {
                prefix: prefix.clone(),
                suffix: suffix.clone(),
            },
            Self::GoalCurrent { .. } => TextAffixes {
                prefix: String::new(),
                suffix: "Gy".into(),
            },
            _ => TextAffixes::default(),
        }
    }
}

type FieldObservation = (Value, String, Option<String>, bool);

pub(super) struct FieldSource {
    model:           Shared,
    rows:            Vec<RowId>,
    cells:           std::rc::Rc<HashMap<RowId, Vec<Entry>>>,
    columns:         HashMap<ColumnId, usize>,
    dependencies:    HashMap<RowId, BTreeSet<FieldKey>>,
    observed:        BTreeMap<FieldKey, Option<FieldObservation>>,
    revision:        Option<u64>,
    order_revision:  OrderRevision,
    published_order: OrderRevision,
}

impl FieldSource {
    fn entry(&self, row: RowId, column: ColumnId) -> Option<&Entry> {
        self.columns.get(&column).and_then(|column| self.cells.get(&row)?.get(*column))
    }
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
    fn order_revision(&self) -> OrderRevision {
        self.order_revision
    }

    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision {
            return ValueState::Missing;
        }
        ValueState::Ready(self.rows.iter().position(|candidate| *candidate == row))
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(entry) = self.entry(row, column) else { return ValueState::Missing };
        entry
            .value(&self.model.lock().expect("authored table observation"))
            .map_or(ValueState::Missing, ValueState::Ready)
    }

    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        let entry = self.entry(row, column);
        let model = self.model.lock().expect("authored table capability");
        let visible = entry.is_some_and(|entry| entry.dependencies().into_iter().flatten().all(|key| model.fields.contains_key(&key)));
        let editable = visible && entry.and_then(Entry::key).is_some();
        CellCapabilities {
            visible,
            readable: visible,
            editable,
            committable: editable,
            redacted: false,
        }
    }

    fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        let Some(entry) = self.entry(row, column) else { return false };
        let Some(key) = entry.key() else { return false };
        let mut model = self.model.lock().expect("authored table write");
        if let Entry::Selection { choice, empty, .. } = entry {
            let CellValue::Bool(checked) = value else { return false };
            return model.set_value(key, Value::Choice(if checked { *choice } else { *empty })).is_ok();
        }
        let value = match value {
            CellValue::Bool(value) => Value::Flag(value),
            CellValue::String(raw) => return model.edit_text(key, raw).is_ok(),
            CellValue::Float(value) => Value::Number(value),
            CellValue::Int(value) => Value::Number(value as f64),
            _ => return false,
        };
        model.set_value(key, value).is_ok()
    }

    fn text_cell_editor(&self, row: RowId, column: ColumnId) -> Option<TextCellEditorSpec> {
        let entry = self.entry(row, column)?;
        if matches!(entry, Entry::Selection { .. }) {
            return None;
        }
        let key = entry.key()?;
        let model = self.model.lock().expect("authored raw draft");
        let field = model.fields.get(&key)?;
        if !matches!(field.value, Value::Number(_) | Value::Text(_)) {
            return None;
        }
        Some(TextCellEditorSpec {
            text:                  field.raw.clone(),
            alignment:             if matches!(field.value, Value::Number(_)) { TextAlign::Right } else { TextAlign::Left },
            max_len_bytes:         Some(128),
            select_all_on_capture: true,
            validation:            if field.error.is_some() {
                ControlValidationState::Error
            } else if matches!(entry, Entry::GoalCurrent { current, limit, at_least } if super::model::compare_goal(&model, *current, *limit, *at_least).is_some_and(|comparison| comparison != super::model::GoalComparison::Met))
            {
                ControlValidationState::Warning
            } else {
                ControlValidationState::Neutral
            },
            pending:               field.dirty(),
            initial_focus:         matches!(entry, Entry::Editor { initial_focus: true, .. }),
        })
    }

    fn text_cell_affixes(&self, row: RowId, column: ColumnId) -> Option<TextAffixes> {
        Some(self.entry(row, column)?.affixes())
    }

    fn edit_text_cell(&mut self, row: RowId, column: ColumnId, edit: TextCellEdit) -> bool {
        let Some(entry) = self.entry(row, column) else { return false };
        if matches!(entry, Entry::Selection { .. }) {
            return false;
        }
        let Some(key) = entry.key() else { return false };
        let mut model = self.model.lock().expect("authored qualified text request");
        match edit {
            TextCellEdit::Change(raw) => model.edit_text(key, raw).map(|_| ()),
            TextCellEdit::Submit(raw) => model.submit_field_text(key, raw),
            TextCellEdit::Cancel => model.cancel_field_text(key),
        }
        .is_ok()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        if self.published_order != self.order_revision {
            self.published_order = self.order_revision;
            return vec![DataInvalidationEvent::BaseOrderReplaced];
        }
        let model = self.model.lock().expect("authored field invalidation");
        if self.revision == Some(model.revision) {
            return Vec::new();
        }
        let mut changed = BTreeSet::new();
        for keys in self.dependencies.values() {
            for key in keys {
                let next = model
                    .fields
                    .get(key)
                    .map(|field| (field.value.clone(), field.raw.clone(), field.error.clone(), field.dirty()));
                if self.observed.get(key) != Some(&next) {
                    changed.insert(*key);
                    self.observed.insert(*key, next);
                }
            }
        }
        self.revision = Some(model.revision);
        let rows: Vec<_> = self
            .rows
            .iter()
            .filter(|row| self.dependencies[row].iter().any(|key| changed.contains(key)))
            .copied()
            .collect();
        if rows.is_empty() {
            Vec::new()
        } else {
            vec![DataInvalidationEvent::CellsInvalidated {
                rows,
                columns: ColumnInvalidationScope::All,
            }]
        }
    }
}

pub(super) fn mount_table(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    model: &Shared,
    columns: &[(&str, f32)],
    cells: Vec<Vec<Entry>>,
    ui: &mut Ui,
    params: FlexParams,
) {
    mount_cells(tree, parent, model, columns, cells, ui, None, params);
}

pub(super) fn mount_goals(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    model: &Shared,
    cells: Vec<Vec<Entry>>,
    ui: &mut Ui,
    params: FlexParams,
) {
    mount_table(
        tree,
        parent,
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
        ui,
        params,
    );
}

pub(super) fn mount_cells(
    tree: &mut halcyon::core::widget_tree::WidgetTree,
    parent: halcyon::core::widget_tree::NodeId,
    model: &Shared,
    columns: &[(&str, f32)],
    cells: Vec<Vec<Entry>>,
    ui: &mut Ui,
    selection: Option<(FieldKey, super::commands::Actions)>,
    params: FlexParams,
) {
    let rows: Vec<_> = (0..cells.len()).map(|index| RowId::from_raw(101 + index as u64 * 7)).collect();
    let entries = std::rc::Rc::new(rows.iter().copied().zip(cells).collect::<HashMap<_, _>>());
    let dependencies = entries
        .iter()
        .map(|(row, cells)| (*row, cells.iter().flat_map(Entry::dependencies).flatten().collect()))
        .collect();
    let mut list = ListView::new(FieldSource {
        model: model.clone(),
        rows: rows.clone(),
        cells: entries.clone(),
        columns: HashMap::new(),
        dependencies,
        observed: BTreeMap::new(),
        revision: None,
        order_revision: OrderRevision(0),
        published_order: OrderRevision(0),
    });
    let mut ids = Vec::new();
    for (index, (caption, width)) in columns.iter().enumerate() {
        let column = if index == columns.len() - 1 {
            Column::new(*width).with_min_width((*width * 0.6).max(64.0)).with_flex(1.0)
        } else {
            Column::new(*width).with_min_width(*width).with_resizable(index != 0)
        };
        let id = list.add_column_raw(caption, column);
        list.adapter_mut().source_mut().columns.insert(id, index);
        ids.push(id);
    }
    if let Some((key, actions)) = &selection {
        let key = *key;
        let actions = actions.clone();
        let subjects: HashMap<_, _> = rows.iter().copied().enumerate().map(|(ordinal, row)| (row, ordinal)).collect();
        let mut policy = list.intent_policy();
        policy.activation_mode = halcyon::widgets::tabular_view::intent_policy::ActivationMode::OnClick;
        list.set_intent_policy(policy);
        list.set_activation_callback(move |row| {
            if let Some(ordinal) = subjects.get(&row) {
                actions(super::commands::Command::Value(key, Value::Choice(*ordinal)));
            }
        });
    }
    let facts = std::rc::Rc::new(std::cell::RefCell::new(paint::Facts::new(entries, ids)));
    facts.borrow_mut().project(&model.lock().expect("initial authored cell facts"));
    list.set_cell_painter(Box::new(paint::Painter::new(facts.clone())));
    list.finalize_config();
    let mounted = mount(tree, parent, list_view(list).with_horizontal_scrollbar(true).with_flex(params).capture()).expect("ordinary authored table assembly");
    let mut revision = None;
    ui.projections.push(Box::new(move |tree, model| {
        if revision == Some(model.revision) {
            return;
        }
        let dirty = facts.borrow_mut().project(model);
        let subject = selection
            .as_ref()
            .and_then(|(key, _)| model.fields.get(key))
            .and_then(|field| rows.get(field.value.choice()))
            .copied();
        let changed = tree
            .update_widget(mounted.handle(), |table, effects| {
                table.refresh_visible_cells();
                let subject_changed = table.set_subject_row(subject);
                if dirty || subject_changed {
                    effects.invalidate_paint();
                }
                dirty || subject_changed
            })
            .expect("retained authored table projection");
        if changed {
            let body = mounted.body_node(tree).expect("current authored table body");
            tree.mark_paint_dirty(body);
        }
        revision = Some(model.revision);
    }));
}
