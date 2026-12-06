use super::super::model::{Planner, Priority, SortField, TaskId};
use chrono::{Datelike, NaiveDate};
use halcyon::{
    core::{
        composition::{ListViewMount, list_view, mount},
        icon::{IconId, IconSize},
        layout::FlexParams,
        math::{Point, RectF},
        paint::Color,
        text_engine::GlyphRun,
        widget::PaintContext,
        widget_tree::{NodeId, WidgetTree},
    },
    engines::cell_source::{DateTimeCellPresentation, Severity},
    model::{date_time::DateTimeSelection, date_value::DateValue},
    widgets::{
        list_view::{CellPainter, DefaultCellPainter, ListView},
        tabular_view::{
            column::{Column, ColumnId},
            data_adapter::{
                AppliedSortSnapshot, BaselineOrderId, CellCapabilities, CellValue, ColumnInvalidationScope, DataInvalidationEvent, DataSource, Extent,
                ListViewRowPresentation, OrderAccess, OrderRevision, OrderWindow, OrderWindowRequest, PolicyInvalidationScope, SortCapability, SortExactness,
                SortKey, SortOperation, SortRequest, SortRequestOutcome, SortSpec, SortTerm, UniverseMode, ValueState,
            },
            intent_policy::TabularIntentPolicy,
            intents::SortDirection,
            row::RowId,
        },
    },
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

const BASELINE: &str = "due-date";
const DONE: ColumnId = ColumnId::from_raw(1);
const TITLE: ColumnId = ColumnId::from_raw(2);
const PRIORITY: ColumnId = ColumnId::from_raw(3);
const DUE: ColumnId = ColumnId::from_raw(4);
const COLOR: ColumnId = ColumnId::from_raw(5);
const COLUMNS: [ColumnId; 5] = [DONE, COLOR, TITLE, PRIORITY, DUE];
const OPEN_TASK_EDITORS: [ColumnId; 2] = [PRIORITY, DUE];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DueUrgency {
    Overdue,
    Today,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
struct TaskPresentation {
    completed:   bool,
    color:       [u8; 3],
    due:         DueUrgency,
    due_caption: String,
    row:         Option<ListViewRowPresentation>,
}

impl TaskPresentation {
    fn icon(&self, column: ColumnId) -> Option<IconId> {
        match column {
            DUE => match self.due {
                DueUrgency::Overdue => Some(IconId::WARNING),
                DueUrgency::Today => Some(IconId::CALENDAR),
                DueUrgency::Other => None,
            },
            _ => None,
        }
    }
}

struct TaskPresentationSnapshot {
    input_revision: u64,
    order_revision: OrderRevision,
    rows:           BTreeMap<TaskId, TaskPresentation>,
}

impl Default for TaskPresentationSnapshot {
    fn default() -> Self {
        Self {
            input_revision: 0,
            order_revision: OrderRevision(0),
            rows:           BTreeMap::new(),
        }
    }
}

struct TaskCellPainter {
    presentation: Rc<RefCell<Rc<TaskPresentationSnapshot>>>,
}

impl CellPainter for TaskCellPainter {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row: RowId,
        column: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        if column == DONE {
            return; // CMS owns the real Checkbox presentation and input.
        }

        let snapshot = Rc::clone(&self.presentation.borrow());
        let Some(facts) = snapshot.rows.get(&TaskId(row.raw())) else {
            return;
        };
        if column == COLOR {
            let snap = |value: f32| (value * cx.scale_factor).round() / cx.scale_factor;
            let left = snap(rect.x + (rect.width - 10.0) * 0.5);
            let top = snap(rect.y + (rect.height - 10.0) * 0.5);
            let right = snap(rect.x + (rect.width + 10.0) * 0.5);
            let bottom = snap(rect.y + (rect.height + 10.0) * 0.5);
            let marker = RectF::new(left, top, right - left, bottom - top);
            let [r, g, b] = facts.color.map(|value| f32::from(value) / 255.0);
            let border_width = cx.one_px();
            cx.scene.push_rect(marker, Color::from_srgb(r, g, b, 1.0), 3, None);
            cx.scene.push_border_rect(marker, cx.theme.colors.borders.default, border_width, 4, None);
            return;
        }
        if column == PRIORITY && !facts.completed {
            return; // An open task uses the resident Choice for this value.
        }

        let text = match value {
            ValueState::Ready(CellValue::String(text)) => text,
            ValueState::Ready(CellValue::DateTime(_)) if column == DUE => facts.due_caption.clone(),
            other => {
                DefaultCellPainter.paint_cell(cx, rect, row, column, other, shaped, selected, font_size, text_padding);
                return;
            }
        };

        let secondary = cx.theme.colors.typography.secondary;
        let normal = if selected { cx.theme.colors.list.text_selected } else { cx.theme.colors.list.text };
        let text_color = if !selected && facts.completed { secondary } else { normal };
        let icon_color = if facts.completed {
            text_color
        } else if column == DUE && facts.due == DueUrgency::Today {
            cx.theme.colors.semantic.warning
        } else if column == DUE && facts.due == DueUrgency::Overdue {
            cx.theme.colors.semantic.error
        } else {
            text_color
        };

        let mut text_x = rect.x
            + if OPEN_TASK_EDITORS.contains(&column) {
                cx.theme.geometry.text_field.padding_x
            } else {
                text_padding
            };
        if let Some(icon) = facts.icon(column) {
            if let Some(definition) = cx.icon_registry.get(icon) {
                let size = IconSize::L.logical_px();
                cx.scene.push_icon(definition, text_x, rect.y + (rect.height - size) / 2.0, size, icon_color, 3);
                text_x += size + 5.0;
            }
        }

        // Display text was resolved by the provider. Use the ordinary text
        // lowering once when this public custom-painter path supplies no run.
        let font_size = if OPEN_TASK_EDITORS.contains(&column) { cx.theme.typography.font_size } else { font_size };
        let fallback;
        let run = if let Some(run) = shaped {
            run
        } else {
            fallback = cx.text_engine.shape(&text, font_size);
            &fallback
        };

        let (ascent, descent) = if column == PRIORITY {
            let metrics = cx.text_engine.font_metrics(font_size);
            (metrics.ascent, metrics.descent)
        } else {
            (run.ascent, run.descent)
        };
        let text_y =
            rect.y + halcyon::core::text_engine::compute_control_text_baseline_y(rect.height, ascent, descent, cx.theme.typography.baseline_offset) - ascent;

        cx.scene.push_text_with_backgrounds(run, text_x, text_y, text_color, Vec::new(), 3, None);
    }
}

pub(crate) fn sort_key(field: SortField) -> SortKey {
    SortKey::Column(match field {
        SortField::Title => TITLE,
        SortField::Priority => PRIORITY,
        SortField::Due => DUE,
        SortField::Completed => DONE,
    })
}

pub(crate) fn sort_field(key: &SortKey) -> Option<SortField> {
    match key {
        SortKey::Column(DONE) => Some(SortField::Completed),
        SortKey::Column(TITLE) => Some(SortField::Title),
        SortKey::Column(PRIORITY) => Some(SortField::Priority),
        SortKey::Column(DUE) => Some(SortField::Due),
        _ => None,
    }
}

pub(crate) struct TaskSource {
    model:              Rc<RefCell<Planner>>,
    projected_input:    u64,
    applied:            AppliedSortSnapshot,
    order:              Vec<RowId>,
    cells:              BTreeMap<TaskId, [CellValue; 5]>,
    completion_by_task: BTreeMap<TaskId, bool>,
    presentation:       Rc<RefCell<Rc<TaskPresentationSnapshot>>>,
    invalidations:      Vec<DataInvalidationEvent>,
    on_completion:      Box<dyn Fn(TaskId, bool)>,
}

impl TaskSource {
    fn new(model: Rc<RefCell<Planner>>, on_completion: impl Fn(TaskId, bool) + 'static) -> Self {
        let mut source = Self {
            model,
            projected_input: 0,
            applied: AppliedSortSnapshot {
                spec:           SortSpec::baseline(BaselineOrderId::new(BASELINE)),
                exactness:      SortExactness::Exact,
                order_revision: OrderRevision(0),
            },
            order: Vec::new(),
            cells: BTreeMap::new(),
            completion_by_task: BTreeMap::new(),
            presentation: Rc::new(RefCell::new(Rc::new(TaskPresentationSnapshot::default()))),
            invalidations: Vec::new(),
            on_completion: Box::new(on_completion),
        };

        source.project(None);
        source.invalidations.clear();

        source
    }

    fn project(&mut self, requested: Option<SortSpec>) {
        let model = self.model.borrow();
        let version = model.order_input_revision();
        let spec = requested.unwrap_or_else(|| self.applied.spec.clone());

        if version == self.projected_input && spec == self.applied.spec {
            return;
        }

        let previous_presentation = Rc::clone(&self.presentation.borrow());
        debug_assert_eq!(previous_presentation.input_revision, self.projected_input);
        debug_assert_eq!(previous_presentation.order_revision, self.applied.order_revision);

        let terms: Vec<_> = spec
            .terms
            .iter()
            .map(|term| {
                let field = sort_field(&term.key).expect("admitted task sort field");
                (field, term.direction == SortDirection::Descending)
            })
            .collect();
        let ids = model.ordered_ids(&terms);
        let order: Vec<_> = ids.iter().map(|id| RowId::from_raw(id.0)).collect();

        // Keep the last published completion of known tasks while they are filtered out.
        let mut completion_changes = Vec::new();
        let mut removed_rows = Vec::new();
        self.completion_by_task.retain(|id, previous| {
            let Some(task) = model.task(*id) else {
                removed_rows.push(RowId::from_raw(id.0));
                return false;
            };

            if *previous != task.completed {
                *previous = task.completed;
                completion_changes.push(RowId::from_raw(id.0));
            }

            true
        });

        let mut next = BTreeMap::new();
        let mut presentation_rows = BTreeMap::new();

        for id in ids {
            let task = model.task(id).expect("order references live task");
            self.completion_by_task.insert(id, task.completed);

            let due = if task.completed {
                DueUrgency::Other
            } else if task.due < model.today() {
                DueUrgency::Overdue
            } else if task.due == model.today() {
                DueUrgency::Today
            } else {
                DueUrgency::Other
            };
            let date = if task.completed {
                "Completed".into()
            } else if task.due == model.today() {
                "Today".into()
            } else if task.due < model.today() && !task.completed {
                "Overdue".into()
            } else if task.due.signed_duration_since(model.today()).num_days() == 1 {
                "Tomorrow".into()
            } else {
                task.due.format("%b %e").to_string()
            };

            presentation_rows.insert(
                id,
                TaskPresentation {
                    completed: task.completed,
                    color: task.color,
                    due,
                    due_caption: date,
                    row: if task.completed {
                        Some(ListViewRowPresentation::Subdued { strength: 0.08 })
                    } else if due == DueUrgency::Overdue {
                        Some(ListViewRowPresentation::Tint {
                            severity: Severity::Error,
                            strength: 0.05,
                        })
                    } else if due == DueUrgency::Today {
                        Some(ListViewRowPresentation::Tint {
                            severity: Severity::Warning,
                            strength: 0.035,
                        })
                    } else if model.today().succ_opt() == Some(task.due) {
                        Some(ListViewRowPresentation::Tint {
                            severity: Severity::Warning,
                            strength: 0.02,
                        })
                    } else {
                        None
                    },
                },
            );

            next.insert(
                id,
                [
                    CellValue::Bool(task.completed),
                    CellValue::String(String::new()),
                    CellValue::String(task.title.clone()),
                    CellValue::String(task.priority.name().into()),
                    CellValue::DateTime(DateTimeSelection::Date(
                        DateValue::new(task.due.year(), task.due.month() as u8, task.due.day() as u8).expect("valid civil due date"),
                    )),
                ],
            );
        }

        drop(model);

        if !removed_rows.is_empty() {
            self.invalidations.push(DataInvalidationEvent::RowsRemoved { rows: removed_rows });
        }

        if order != self.order || spec != self.applied.spec || self.applied.order_revision.0 == 0 {
            self.applied = AppliedSortSnapshot {
                spec,
                exactness: SortExactness::Exact,
                order_revision: OrderRevision(self.applied.order_revision.0.checked_add(1).expect("task order revision exhausted")),
            };
            self.invalidations.push(DataInvalidationEvent::BaseOrderReplaced);
        }

        for (row, values) in &next {
            if let Some(previous) = self.cells.get(row) {
                let old = previous_presentation.rows.get(row);
                let facts = &presentation_rows[row];
                let completion_changed = old.is_none_or(|old| old.completed != facts.completed);
                let row_presentation_changed = old.is_none_or(|old| old.row != facts.row);
                let urgency_changed = old.is_none_or(|old| old.due != facts.due || old.due_caption != facts.due_caption);
                let columns: Vec<_> = COLUMNS
                    .into_iter()
                    .zip(previous.iter().zip(values))
                    .filter_map(|(column, (a, b))| {
                        let appearance_changed = match column {
                            COLOR => old.is_none_or(|old| old.color != facts.color),
                            TITLE => completion_changed,
                            PRIORITY => completion_changed,
                            DUE => completion_changed || urgency_changed,
                            _ => false,
                        };

                        (a != b || appearance_changed || row_presentation_changed).then_some(column)
                    })
                    .collect();

                if !columns.is_empty() {
                    self.invalidations.push(DataInvalidationEvent::CellsInvalidated {
                        rows:    vec![RowId::from_raw(row.0)],
                        columns: ColumnInvalidationScope::Specific(columns),
                    });
                }
            }
        }

        if !completion_changes.is_empty() {
            let outside_visible_window: Vec<_> = completion_changes
                .iter()
                .copied()
                .filter(|row| {
                    let id = TaskId(row.raw());
                    !self.cells.contains_key(&id) || !next.contains_key(&id)
                })
                .collect();

            if !outside_visible_window.is_empty() {
                self.invalidations.push(DataInvalidationEvent::CellsInvalidated {
                    rows:    outside_visible_window,
                    columns: ColumnInvalidationScope::Specific(OPEN_TASK_EDITORS.to_vec()),
                });
            }

            self.invalidations.push(DataInvalidationEvent::PolicyInvalidated {
                scope: PolicyInvalidationScope::Cells(
                    completion_changes
                        .into_iter()
                        .flat_map(|row| OPEN_TASK_EDITORS.map(|column| (row, column)))
                        .collect(),
                ),
            });
        }

        self.order = order;
        self.cells = next;
        *self.presentation.borrow_mut() = Rc::new(TaskPresentationSnapshot {
            input_revision: version,
            order_revision: self.applied.order_revision,
            rows:           presentation_rows,
        });
        self.projected_input = version;
    }

    fn resolve(&self, operation: SortOperation) -> Result<SortSpec, &'static str> {
        let mut spec = self.applied.spec.clone();

        match operation {
            SortOperation::CycleReplace(key) => {
                let prior = spec.terms.iter().find(|term| term.key == key).map(|term| term.direction);
                spec.terms.clear();

                match prior {
                    None => spec.terms.push(SortTerm::new(key, SortDirection::Ascending)),
                    Some(SortDirection::Ascending) => spec.terms.push(SortTerm::new(key, SortDirection::Descending)),
                    Some(SortDirection::Descending) => {}
                }
            }
            SortOperation::CycleAdditive(key) => {
                if let Some(index) = spec.terms.iter().position(|term| term.key == key) {
                    if spec.terms[index].direction == SortDirection::Ascending {
                        spec.terms[index].direction = SortDirection::Descending;
                    } else {
                        spec.terms.remove(index);
                    }
                } else {
                    spec.terms.push(SortTerm::new(key, SortDirection::Ascending));
                }
            }
            SortOperation::SetDirection { key, direction, additive } => {
                if !additive {
                    spec.terms.clear();
                }

                if let Some(term) = spec.terms.iter_mut().find(|term| term.key == key) {
                    term.direction = direction;
                } else {
                    spec.terms.push(SortTerm::new(key, direction));
                }
            }
            SortOperation::RemoveTerm(key) => spec.terms.retain(|term| term.key != key),
            SortOperation::ClearToBaseline(baseline) => spec = SortSpec::baseline(baseline),
            SortOperation::ApplySpec(value) => spec = value,
            SortOperation::CancelPending(_) => return Err("Task sorting is synchronous."),
        }

        if spec.baseline.as_str() != BASELINE {
            return Err("Unknown task baseline.");
        }
        for (index, term) in spec.terms.iter().enumerate() {
            if sort_field(&term.key).is_none() || !term.parameters.is_null() || spec.terms[..index].iter().any(|prior| prior.key == term.key) {
                return Err("Unsupported or duplicate task sort field.");
            }
        }

        Ok(spec)
    }
}

impl DataSource for TaskSource {
    fn order_access(&self) -> OrderAccess {
        OrderAccess::Windowed
    }

    fn order_revision(&self) -> OrderRevision {
        self.applied.order_revision
    }

    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        if request.revision != self.order_revision() {
            return ValueState::Error {
                error: Some("Stale task order revision.".into()),
            };
        }

        let start = request.start.min(self.order.len());
        let end = start.saturating_add(request.length).min(self.order.len());

        ValueState::Ready(OrderWindow {
            revision: request.revision,
            start,
            row_ids: self.order[start..end].to_vec(),
        })
    }

    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision() {
            return ValueState::Error {
                error: Some("Stale task order revision.".into()),
            };
        }

        ValueState::Ready(self.order.iter().position(|id| *id == row))
    }

    fn sort_key_for_column(&self, column: ColumnId) -> Option<SortKey> {
        let key = SortKey::Column(column);
        sort_field(&key).map(|_| key)
    }

    fn sort_capability(&self, key: &SortKey) -> SortCapability {
        if sort_field(key).is_some() { SortCapability::exact() } else { SortCapability::Unsupported }
    }

    fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        Some(self.applied.clone())
    }

    fn request_sort(&mut self, request: SortRequest) -> SortRequestOutcome {
        match self.resolve(request.operation) {
            Ok(spec) => {
                self.project(Some(spec));

                SortRequestOutcome::Applied {
                    request_id: request.request_id,
                    snapshot:   self.applied.clone(),
                }
            }
            Err(reason) => SortRequestOutcome::Rejected {
                request_id:       request.request_id,
                reason:           reason.into(),
                current_snapshot: self.applied_sort(),
            },
        }
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.order.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        COLUMNS
            .iter()
            .position(|id| *id == column)
            .and_then(|index| self.cells.get(&TaskId(row.raw())).map(|cells| cells[index].clone()))
            .map_or(ValueState::Missing, ValueState::Ready)
    }

    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        let live = self.cells.contains_key(&TaskId(row.raw()));
        let editable = live
            && (column == DONE
                || (OPEN_TASK_EDITORS.contains(&column) && self.presentation.borrow().rows.get(&TaskId(row.raw())).is_some_and(|facts| !facts.completed)));

        CellCapabilities {
            editable,
            committable: editable,
            ..CellCapabilities::default()
        }
    }

    fn date_time_cell_presentation(&self, row: RowId, column: ColumnId) -> Option<DateTimeCellPresentation> {
        if column != DUE {
            return None;
        }

        let snapshot = self.presentation.borrow();
        let facts = snapshot.rows.get(&TaskId(row.raw()))?;

        Some(DateTimeCellPresentation {
            caption:  facts.due_caption.clone(),
            severity: match facts.due {
                DueUrgency::Overdue => Severity::Error,
                DueUrgency::Today => Severity::Warning,
                DueUrgency::Other => Severity::Neutral,
            },
            subdued:  facts.completed,
        })
    }

    fn row_presentation(&self, row: RowId) -> Option<ListViewRowPresentation> {
        self.presentation.borrow().rows.get(&TaskId(row.raw())).and_then(|facts| facts.row)
    }

    fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        let id = TaskId(row.raw());
        if !self.cells.contains_key(&id) || !self.model.borrow().contains_visible(id) {
            return false;
        }

        match (column, value) {
            (DONE, CellValue::Bool(done)) => {
                if !self.model.borrow_mut().complete(id, done) {
                    return false;
                }

                self.project(None);
                (self.on_completion)(id, done);

                true
            }
            (PRIORITY, CellValue::String(label)) => {
                let Some(priority) = Priority::ALL.into_iter().find(|p| p.name() == label) else {
                    return false;
                };

                if !self.model.borrow_mut().set_priority(id, priority) {
                    return false;
                }

                self.project(None);

                true
            }
            (DUE, CellValue::DateTime(DateTimeSelection::Date(date))) => {
                if self.model.borrow().task(id).is_none_or(|task| task.completed) {
                    return false;
                }
                let Some(date) = NaiveDate::from_ymd_opt(date.year, date.month.into(), date.day.into()) else {
                    return false;
                };

                if !self.model.borrow_mut().set_due(id, date) {
                    return false;
                }

                self.project(None);

                true
            }
            _ => false,
        }
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        self.project(None);

        std::mem::take(&mut self.invalidations)
    }
}

pub(crate) fn mount_task_list(
    tree: &mut WidgetTree,
    parent: NodeId,
    model: Rc<RefCell<Planner>>,
    on_focus: impl Fn(Option<TaskId>) + 'static,
    on_inspect: impl Fn(TaskId) + 'static,
    on_completion: impl Fn(TaskId, bool) + 'static,
    on_context: impl Fn(TaskId, Point, Vec<TaskId>) + 'static,
) -> ListViewMount<TaskSource> {
    let source = TaskSource::new(model, on_completion);
    let painter = TaskCellPainter {
        presentation: Rc::clone(&source.presentation),
    };

    let mut list = ListView::new(source).with_exterior_edges(true);
    list.set_cell_painter(Box::new(painter));
    list.set_intent_policy(TabularIntentPolicy::multi());

    list.set_focused_row_callback(move |row| {
        on_focus(row.map(|row| TaskId(row.raw())));
    });

    list.set_activation_callback(move |row| on_inspect(TaskId(row.raw())));

    list.set_row_context_callback(move |row, point, targets| {
        on_context(TaskId(row.raw()), point, targets.iter().map(|id| TaskId(id.raw())).collect());
    });

    list.add_column_raw(
        "",
        Column::with_id(DONE, 24.0)
            .with_min_width(24.0)
            .with_max_width(24.0)
            .with_reorderable(false)
            .with_sortable(false),
    );
    list.add_column_raw(
        "",
        Column::with_id(COLOR, 18.0)
            .with_min_width(18.0)
            .with_max_width(18.0)
            .with_resizable(false)
            .with_reorderable(false)
            .with_sortable(false),
    );
    list.add_column_raw("Task", Column::with_id(TITLE, 210.0).with_min_width(128.0).with_flex(1.0));
    list.add_column_raw("Priority", Column::with_id(PRIORITY, 96.0));
    list.set_column_combo_options(PRIORITY, Priority::ALL.into_iter().map(|p| (p.name().into(), p.name().into())).collect());
    list.add_column_raw("Due date", Column::with_id(DUE, 120.0));

    list.finalize_config();

    mount(tree, parent, list_view(list).with_horizontal_scrollbar(true).with_flex(FlexParams::flexible(1.0)).capture()).expect("TODO task ListView assembly")
}

#[cfg(test)]
mod tests {
    use super::{super::super::model::Edit, *};
    use chrono::NaiveDate;
    use halcyon::widgets::tabular_view::data_adapter::SortRequestId;

    #[test]
    fn confirmed_deletion_of_known_hidden_task_emits_death_without_filter_death() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap())));
        let mut source = TaskSource::new(model.clone(), |_, _| {});
        let row = RowId::from_raw(1);

        model.borrow_mut().filter(|filters| filters.query = "No such task".into());
        let hidden = source.drain_invalidation_events();

        assert!(source.row_ids().is_empty());
        assert!(hidden.iter().any(|e| matches!(e, DataInvalidationEvent::BaseOrderReplaced)));
        assert!(!hidden.iter().any(|e| matches!(e, DataInvalidationEvent::RowsRemoved { .. })));
        assert!(source.completion_by_task.contains_key(&TaskId(1)));

        assert!(model.borrow_mut().delete(TaskId(1)));
        let deleted = source.drain_invalidation_events();

        assert!(
            deleted
                .iter()
                .any(|e| matches!(e, DataInvalidationEvent::RowsRemoved { rows } if rows == &[row]))
        );
        assert!(!source.completion_by_task.contains_key(&TaskId(1)));
        assert!(source.drain_invalidation_events().is_empty(), "death is delivered once");
    }

    #[test]
    fn row_presentation_uses_committed_status_and_civil_date_with_exact_invalidation() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let model = Rc::new(RefCell::new(Planner::new(today)));
        let mut source = TaskSource::new(model.clone(), |_, _| {});

        assert_eq!(
            source.row_presentation(RowId::from_raw(1)),
            Some(ListViewRowPresentation::Tint {
                severity: Severity::Error,
                strength: 0.05,
            })
        );
        assert_eq!(source.row_presentation(RowId::from_raw(2)), Some(ListViewRowPresentation::Subdued { strength: 0.08 }));
        assert_eq!(
            source.row_presentation(RowId::from_raw(11)),
            Some(ListViewRowPresentation::Tint {
                severity: Severity::Warning,
                strength: 0.035,
            })
        );
        assert_eq!(
            source.row_presentation(RowId::from_raw(17)),
            Some(ListViewRowPresentation::Tint {
                severity: Severity::Warning,
                strength: 0.02,
            })
        );
        assert_eq!(source.row_presentation(RowId::from_raw(4)), None);

        let revision = source.order_revision();
        model.borrow_mut().set_today(today.succ_opt().unwrap());
        let changes = source.drain_invalidation_events();

        assert_eq!(source.order_revision(), revision);
        assert_eq!(
            source.row_presentation(RowId::from_raw(17)),
            Some(ListViewRowPresentation::Tint {
                severity: Severity::Warning,
                strength: 0.035,
            })
        );
        assert!(changes.iter().any(|change| matches!(change,
            DataInvalidationEvent::CellsInvalidated { rows, columns: ColumnInvalidationScope::Specific(columns) }
            if rows == &[RowId::from_raw(17)] && columns == &COLUMNS)));

        assert!(source.commit_cell(RowId::from_raw(17), DONE, CellValue::Bool(true)));
        assert_eq!(source.row_presentation(RowId::from_raw(17)), Some(ListViewRowPresentation::Subdued { strength: 0.08 }));

        assert!(source.commit_cell(RowId::from_raw(17), DONE, CellValue::Bool(false)));
        assert_eq!(
            source.row_presentation(RowId::from_raw(17)),
            Some(ListViewRowPresentation::Tint {
                severity: Severity::Warning,
                strength: 0.035,
            })
        );
    }

    #[test]
    fn presentation_icons_use_registered_existing_definitions() {
        let registry = halcyon::core::icons::builtin_registry();

        for icon in [IconId::WARNING, IconId::CALENDAR] {
            let definition = registry.get(icon).expect("task presentation uses a registered icon");
            assert!(!definition.layers.is_empty());
        }
    }

    #[test]
    fn prepared_presentation_tracks_commits_and_style_invalidation() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let model = Rc::new(RefCell::new(Planner::new(today)));
        let mut source = TaskSource::new(Rc::clone(&model), |_, _| {});
        let row = RowId::from_raw(11);
        let id = TaskId(11);
        let initial = Rc::clone(&source.presentation.borrow());
        let order_revision = source.order_revision();
        let due_text = source.read_cell(row, DUE);

        assert_eq!(initial.rows[&id].due, DueUrgency::Today);
        assert_eq!(source.read_cell(row, PRIORITY), ValueState::Ready(CellValue::String("High".into())));
        assert_eq!(initial.rows[&id].icon(DUE), Some(IconId::CALENDAR));

        assert!(source.commit_cell(row, DONE, CellValue::Bool(true)));
        assert_eq!(source.read_cell(row, DUE), due_text);
        assert_eq!(source.order_revision(), order_revision);
        assert_eq!(
            source.drain_invalidation_events(),
            [
                DataInvalidationEvent::CellsInvalidated {
                    rows:    vec![row],
                    columns: ColumnInvalidationScope::Specific(COLUMNS.to_vec()),
                },
                DataInvalidationEvent::PolicyInvalidated {
                    scope: PolicyInvalidationScope::Cells(vec![(row, PRIORITY), (row, DUE)]),
                }
            ]
        );

        let completed = Rc::clone(&source.presentation.borrow());
        assert!(completed.rows[&id].completed);
        assert_eq!(completed.rows[&id].due, DueUrgency::Other);
        assert_eq!(completed.rows[&id].icon(DUE), None);
        assert_eq!(completed.order_revision, source.order_revision());
        assert_eq!(completed.input_revision, model.borrow().order_input_revision());
        assert!(!initial.rows[&id].completed); // A published snapshot remains immutable.

        assert!(source.commit_cell(row, DONE, CellValue::Bool(false)));
        source.drain_invalidation_events();
        assert!(model.borrow_mut().edit(id, Edit::Priority(Priority::Low)));
        model.borrow_mut().apply(id).unwrap();
        assert_eq!(
            source.drain_invalidation_events(),
            [DataInvalidationEvent::CellsInvalidated {
                rows:    vec![row],
                columns: ColumnInvalidationScope::Specific(vec![PRIORITY]),
            }]
        );
        assert_eq!(source.read_cell(row, PRIORITY), ValueState::Ready(CellValue::String("Low".into())));

        model.borrow_mut().set_today(today + chrono::Duration::days(1));
        let changes = source.drain_invalidation_events();

        assert!(changes.iter().any(|event| matches!(
            event,
            DataInvalidationEvent::CellsInvalidated {
                rows,
                columns: ColumnInvalidationScope::Specific(columns),
            } if rows.contains(&row) && columns.contains(&DUE)
        )));

        let current = Rc::clone(&source.presentation.borrow());
        assert_eq!(current.rows[&id].due, DueUrgency::Overdue);
        assert_eq!(current.rows[&id].icon(DUE), Some(IconId::WARNING));
        assert_eq!(current.rows[&TaskId(19)].due, DueUrgency::Other);
    }

    #[test]
    fn prepared_snapshot_follows_confirmed_identity_order_and_empty_results() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
        let initial_count = model.borrow().counts().total;
        let mut source = TaskSource::new(Rc::clone(&model), |_, _| {});
        let initial = Rc::clone(&source.presentation.borrow());

        source.project(None);
        assert!(Rc::ptr_eq(&initial, &source.presentation.borrow()));

        model.borrow_mut().filter(|filters| filters.query = "asdasd".into());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        assert!(source.presentation.borrow().rows.is_empty());
        assert!(source.cells.is_empty());
        assert_eq!(initial.rows.len(), initial_count);

        model.borrow_mut().filter(|filters| filters.query = "Rust".into());
        source.drain_invalidation_events();
        let outcome = source.request_sort(SortRequest {
            request_id: SortRequestId(1),
            operation:  SortOperation::SetDirection {
                key:       sort_key(SortField::Title),
                direction: SortDirection::Descending,
                additive:  false,
            },
        });

        assert!(matches!(outcome, SortRequestOutcome::Applied { .. }));
        let snapshot = Rc::clone(&source.presentation.borrow());
        assert_eq!(snapshot.order_revision, source.order_revision());
        assert_eq!(snapshot.input_revision, model.borrow().order_input_revision());
        assert_eq!(snapshot.rows.keys().copied().collect::<Vec<_>>(), [TaskId(19), TaskId(21)]);

        for row in &source.order {
            let facts = &snapshot.rows[&TaskId(row.raw())];
            assert_eq!(source.read_cell(*row, DONE), ValueState::Ready(CellValue::Bool(facts.completed)));
            assert_eq!(source.read_cell(*row, PRIORITY), ValueState::Ready(CellValue::String("Normal".into())));
        }

        assert!(!snapshot.rows.contains_key(&TaskId(11)));
    }

    #[test]
    fn task_color_publishes_only_on_apply_with_marker_only_invalidation() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
        let mut source = TaskSource::new(model.clone(), |_, _| {});
        let id = TaskId(11);
        let row = RowId::from_raw(id.0);
        let original = model.borrow().task(id).unwrap().clone();
        let neighbor = model.borrow().task(TaskId(1)).unwrap().clone();
        let initial = Rc::clone(&source.presentation.borrow());
        let order = source.order.clone();
        let revision = source.order_revision();
        let values = COLUMNS.map(|column| source.read_cell(row, column));
        let changed = original.color.map(|value| value ^ 0x7f);

        assert_eq!(initial.rows[&id].color, original.color);
        assert_eq!(source.read_cell(row, COLOR), ValueState::Ready(CellValue::String(String::new())));
        let capabilities = source.capabilities(row, COLOR);
        assert!(capabilities.visible && capabilities.readable);
        assert!(!capabilities.editable && !capabilities.committable);
        assert!(!source.commit_cell(row, COLOR, CellValue::String("not an editor".into())));
        assert_eq!(source.sort_key_for_column(COLOR), None);
        assert!(matches!(source.sort_capability(&SortKey::Column(COLOR)), SortCapability::Unsupported));

        assert!(model.borrow_mut().edit(id, Edit::Color(changed)));
        assert!(source.drain_invalidation_events().is_empty());
        assert!(Rc::ptr_eq(&initial, &source.presentation.borrow()));
        assert_eq!(model.borrow().task(id).unwrap(), &original);
        assert!(model.borrow_mut().cancel(id));
        assert!(source.drain_invalidation_events().is_empty());
        assert!(Rc::ptr_eq(&initial, &source.presentation.borrow()));

        assert!(model.borrow_mut().edit(id, Edit::Color(changed)));
        assert!(model.borrow_mut().apply(id).unwrap());
        assert_eq!(
            source.drain_invalidation_events(),
            [DataInvalidationEvent::CellsInvalidated {
                rows:    vec![row],
                columns: ColumnInvalidationScope::Specific(vec![COLOR]),
            }]
        );
        assert_eq!(source.order_revision(), revision);
        assert_eq!(source.order, order);
        assert_eq!(COLUMNS.map(|column| source.read_cell(row, column)), values);
        assert_eq!(initial.rows[&id].color, original.color, "older published snapshot stays immutable");
        assert_eq!(source.presentation.borrow().rows[&id].color, changed);
        assert_eq!(model.borrow().task(TaskId(1)).unwrap(), &neighbor);
        let mut expected = original;
        expected.color = changed;
        assert_eq!(model.borrow().task(id).unwrap(), &expected);
        assert!(source.drain_invalidation_events().is_empty());
    }

    #[test]
    fn task_marker_painter_keeps_committed_rgb_for_selected_completed_and_themes() {
        use halcyon::{
            core::{
                animation::Timeline,
                event::KeyboardAuthorityMode,
                layout_transition::InterpolatedVisualRects,
                scene::{SceneBuilder, SceneNode},
                theme::Theme,
            },
            platform::font_manager_text_engine::FontManagerTextEngine,
        };

        for (theme, rgb, scale) in [(Theme::light(), [250, 251, 252], 1.0), (Theme::dark(), [3, 5, 7], 2.0)] {
            for (completed, selected) in [(false, false), (true, true)] {
                let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
                let id = TaskId(11);
                assert!(model.borrow_mut().edit(id, Edit::Color(rgb)));
                assert!(model.borrow_mut().apply(id).unwrap());
                if completed {
                    assert!(model.borrow_mut().complete(id, true));
                }
                let source = TaskSource::new(model.clone(), |_, _| {});
                let painter = TaskCellPainter {
                    presentation: Rc::clone(&source.presentation),
                };
                let row = RowId::from_raw(id.0);
                let rect = RectF::new(11.25, 21.25, 18.0, 24.0);
                let tree = WidgetTree::new();
                let mut scene = SceneBuilder::with_scale_factor(scale);
                let mut text = FontManagerTextEngine::new_with_system_ui();
                let icons = halcyon::core::icons::builtin_registry();
                let timeline = Timeline::new();
                let interpolated = InterpolatedVisualRects::default();
                let mut overlays = Vec::new();
                let mut tooltips = Vec::new();
                let mut cx = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut text,
                    &icons,
                    0,
                    &timeline,
                    &interpolated,
                    &mut overlays,
                    &mut tooltips,
                    scale,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                let _model_guard = model.borrow_mut();
                painter.paint_cell(&mut cx, rect, row, COLOR, source.read_cell(row, COLOR), None, selected, 14.0, 6.0);
                drop(cx);
                let output = scene.build();
                assert_eq!(output.root.len(), 2);
                let SceneNode::Rect(fill) = &output.root[0] else {
                    panic!("marker fill missing")
                };
                let SceneNode::BorderRect(border) = &output.root[1] else {
                    panic!("marker border missing")
                };
                let [r, g, b] = rgb.map(|value| f32::from(value) / 255.0);
                let expected: halcyon::core::scene::Color = Color::from_srgb(r, g, b, 1.0).into();
                assert_eq!(fill.color, expected);
                assert_eq!(fill.color.a, 1.0);
                assert_eq!((fill.rect.width, fill.rect.height), (10.0, 10.0));
                assert_eq!((fill.rect.x * scale).fract(), 0.0);
                assert_eq!((fill.rect.y * scale).fract(), 0.0);
                assert!((fill.rect.x + 5.0 - (rect.x + rect.width * 0.5)).abs() <= 0.5 / scale);
                assert!((fill.rect.y + 5.0 - (rect.y + rect.height * 0.5)).abs() <= 0.5 / scale);
                assert_eq!(border.rect, fill.rect);
                assert_eq!(border.border_width * scale, 1.0);
                let expected_border: halcyon::core::scene::Color = theme.colors.borders.default.into();
                assert_eq!(border.border_color, expected_border);
            }
        }
    }

    #[test]
    fn empty_and_restored_orders_publish_the_current_editable_rows() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
        let initial_counts = model.borrow().counts();
        let mut source = TaskSource::new(Rc::clone(&model), |_, _| {});
        let first = RowId::from_raw(9);
        let initial_revision = source.order_revision();

        assert!(matches!(source.extent(), Extent::Exact(count) if count == initial_counts.total));
        assert!(source.capabilities(first, DONE).editable);

        model.borrow_mut().filter(|f| f.query = "asdasd".into());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        let empty_revision = source.order_revision();
        assert_ne!(empty_revision, initial_revision);
        assert!(matches!(source.extent(), Extent::Exact(0)));
        assert_eq!(source.locate_row(empty_revision, first), ValueState::Ready(None));
        assert_eq!(source.read_cell(first, DONE), ValueState::Missing);
        assert!(!source.capabilities(first, DONE).editable);
        assert!(!source.commit_cell(first, DONE, CellValue::Bool(false)));
        assert_eq!(model.borrow().counts().completed, initial_counts.completed);

        model.borrow_mut().filter(|f| f.query.clear());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        assert!(matches!(source.extent(), Extent::Exact(count) if count == initial_counts.total));
        assert_ne!(source.order_revision(), empty_revision);
        assert!(source.capabilities(first, DONE).editable);
        assert!(model.borrow().current().is_none());

        model.borrow_mut().filter(|f| f.query = "Rust".into());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        let subset = source
            .order_window(OrderWindowRequest {
                revision: source.order_revision(),
                start:    0,
                length:   2,
            })
            .unwrap();

        assert_eq!(subset.row_ids, [RowId::from_raw(19), RowId::from_raw(21)]);
        assert!(!source.capabilities(first, DONE).editable);
        assert!(subset.row_ids.iter().all(|&row| source.capabilities(row, DONE).editable));
    }

    #[test]
    fn confirmed_windows_and_cell_edits_share_one_provider() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
        let mut source = TaskSource::new(Rc::clone(&model), |_, _| {});
        let baseline = source.order_revision();
        let first = source
            .order_window(OrderWindowRequest {
                revision: baseline,
                start:    0,
                length:   2,
            })
            .unwrap();

        assert_eq!(first.row_ids, [RowId::from_raw(9), RowId::from_raw(1)]);

        let outcome = source.request_sort(SortRequest {
            request_id: SortRequestId(1),
            operation:  SortOperation::SetDirection {
                key:       sort_key(SortField::Priority),
                direction: SortDirection::Descending,
                additive:  false,
            },
        });
        let SortRequestOutcome::Applied { snapshot, .. } = outcome else {
            panic!("Sort was not confirmed");
        };

        assert_ne!(snapshot.order_revision, baseline);
        assert!(matches!(
            source.order_window(OrderWindowRequest {
                revision: baseline,
                start:    0,
                length:   2,
            }),
            ValueState::Error { .. }
        ));
        assert_eq!(source.locate_row(snapshot.order_revision, RowId::from_raw(1)), ValueState::Ready(Some(0)));
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);

        let row = RowId::from_raw(11);
        model.borrow_mut().edit(TaskId(11), Edit::Notes("Keep this draft".into()));
        assert!(source.commit_cell(row, DONE, CellValue::Bool(true)));
        assert_eq!(source.order_revision(), snapshot.order_revision);
        assert_eq!(
            source.drain_invalidation_events(),
            [
                DataInvalidationEvent::CellsInvalidated {
                    rows:    vec![row],
                    columns: ColumnInvalidationScope::Specific(COLUMNS.to_vec()),
                },
                DataInvalidationEvent::PolicyInvalidated {
                    scope: PolicyInvalidationScope::Cells(vec![(row, PRIORITY), (row, DUE)]),
                }
            ]
        );
        assert_eq!(model.borrow().draft(TaskId(11)).unwrap().notes, "Keep this draft");
    }

    #[test]
    fn priority_choice_commits_validate_identity_and_preserve_other_draft_fields() {
        let model = Rc::new(RefCell::new(Planner::new(NaiveDate::from_ymd_opt(2026, 11, 29).unwrap())));
        let mut source = TaskSource::new(model.clone(), |_, _| {});
        let id = TaskId(11);
        let row = RowId::from_raw(id.0);

        model.borrow_mut().edit(id, Edit::Notes("Keep pending notes".into()));
        model.borrow_mut().edit(id, Edit::Priority(Priority::Low));
        assert!(source.capabilities(row, PRIORITY).editable);
        assert!(!source.commit_cell(row, PRIORITY, CellValue::String("invalid".into())));
        assert!(!source.commit_cell(row, PRIORITY, CellValue::Bool(true)));
        assert!(!source.commit_cell(RowId::from_raw(999), PRIORITY, CellValue::String("High".into())));
        assert!(source.commit_cell(row, PRIORITY, CellValue::String("Normal".into())));
        assert_eq!(model.borrow().task(id).unwrap().priority, Priority::Normal);
        assert_eq!(model.borrow().draft(id).unwrap().priority, Priority::Normal);
        assert_eq!(model.borrow().draft(id).unwrap().notes, "Keep pending notes");
        assert!(model.borrow().has_draft(id));
        assert_eq!(source.read_cell(row, PRIORITY), ValueState::Ready(CellValue::String("Normal".into())));

        model.borrow_mut().filter(|f| f.query = "asdasd".into());
        source.drain_invalidation_events();
        assert!(!source.capabilities(row, PRIORITY).editable);
        assert!(!source.commit_cell(row, PRIORITY, CellValue::String("High".into())));

        model.borrow_mut().filter(|f| f.query.clear());
        source.drain_invalidation_events();
        assert!(source.capabilities(row, PRIORITY).editable);
        assert_eq!(model.borrow().task(id).unwrap().priority, Priority::Normal);
    }

    #[test]
    fn completed_due_is_readonly_and_reopens_without_changing_date_or_other_draft() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let model = Rc::new(RefCell::new(Planner::new(today)));
        let row = RowId::from_raw(19);
        let id = TaskId(19);

        assert!(model.borrow_mut().complete(id, false));
        assert!(model.borrow_mut().edit(id, Edit::Notes("Keep pending notes".into())));
        assert!(model.borrow_mut().complete(id, true));

        let mut source = TaskSource::new(model.clone(), |_, _| {});
        let original = source.read_cell(row, DUE).unwrap();

        assert!(!source.capabilities(row, DUE).editable);
        assert!(!source.capabilities(row, DUE).committable);
        let display = source.date_time_cell_presentation(row, DUE).unwrap();
        assert_eq!(display.caption, "Completed");
        assert!(display.subdued);
        assert!(!source.commit_cell(row, DUE, CellValue::DateTime(DateTimeSelection::Date(DateValue::new(2026, 11, 30).unwrap(),))));
        assert_eq!(source.read_cell(row, DUE).unwrap(), original);

        assert!(source.commit_cell(row, DONE, CellValue::Bool(false)));
        assert!(source.capabilities(row, DUE).editable);
        assert!(source.capabilities(row, DUE).committable);
        assert_eq!(source.date_time_cell_presentation(row, DUE).unwrap().caption, "Today");
        assert_eq!(source.read_cell(row, DUE).unwrap(), original);
        assert_eq!(model.borrow().draft(id).unwrap().notes, "Keep pending notes");
        assert_eq!(model.borrow().draft(id).unwrap().due, today);

        let events = source.drain_invalidation_events();
        assert!(events.contains(&DataInvalidationEvent::PolicyInvalidated {
            scope: PolicyInvalidationScope::Cells(vec![(row, PRIORITY), (row, DUE)]),
        }));
    }

    #[test]
    fn completed_priority_retires_table_policy_across_filter_and_reopen() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let model = Rc::new(RefCell::new(Planner::new(today)));
        let mut source = TaskSource::new(Rc::clone(&model), |_, _| {});
        let id = TaskId(11);
        let row = RowId::from_raw(id.0);
        let cells = || DataInvalidationEvent::CellsInvalidated {
            rows:    vec![row],
            columns: ColumnInvalidationScope::Specific(vec![PRIORITY, DUE]),
        };
        let policy = || DataInvalidationEvent::PolicyInvalidated {
            scope: PolicyInvalidationScope::Cells(vec![(row, PRIORITY), (row, DUE)]),
        };

        assert!(source.capabilities(row, PRIORITY).editable);
        assert!(model.borrow_mut().complete(id, true));
        assert!(source.capabilities(row, PRIORITY).editable, "stale provider snapshot");
        assert!(!source.commit_cell(row, PRIORITY, CellValue::String("Low".into())));
        source.drain_invalidation_events();

        let priority = ValueState::Ready(CellValue::String("High".into()));
        assert_eq!(source.read_cell(row, PRIORITY), priority);
        for column in [PRIORITY, DUE] {
            let capabilities = source.capabilities(row, column);
            assert!(capabilities.readable);
            assert!(!capabilities.editable && !capabilities.committable);
        }
        assert!(source.capabilities(row, DONE).committable);

        model.borrow_mut().filter(|filters| filters.query = "Rust".into());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        assert!(model.borrow_mut().edit(id, Edit::Completed(false)));
        assert!(source.drain_invalidation_events().is_empty());
        model.borrow_mut().apply(id).unwrap();
        assert_eq!(source.drain_invalidation_events(), [cells(), policy()]);

        model.borrow_mut().filter(|filters| filters.query.clear());
        assert_eq!(source.drain_invalidation_events(), [DataInvalidationEvent::BaseOrderReplaced]);
        assert_eq!(source.read_cell(row, PRIORITY), priority);
        assert!(source.capabilities(row, PRIORITY).editable);
        assert!(source.capabilities(row, DUE).committable);
    }

    #[test]
    fn typed_due_cell_validates_identity_and_reprojects_order_and_presentation() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let model = Rc::new(RefCell::new(Planner::new(today)));
        let mut source = TaskSource::new(model.clone(), |_, _| {});
        let id = TaskId(11);
        let row = RowId::from_raw(11);
        let before = source.order_revision();

        model.borrow_mut().edit(id, Edit::Notes("Retain notes".into()));
        let typed = DateTimeSelection::Date(DateValue::new(2026, 11, 25).unwrap());
        assert!(!source.commit_cell(row, DUE, CellValue::String("Nov 25".into())));
        assert!(!source.commit_cell(
            row,
            DUE,
            CellValue::DateTime(DateTimeSelection::Date(DateValue {
                year:  2026,
                month: 2,
                day:   30,
            },))
        ));
        assert!(source.commit_cell(row, DUE, CellValue::DateTime(typed)));
        assert_ne!(source.order_revision(), before);
        assert_eq!(source.order[0], row);
        assert_eq!(source.read_cell(row, DUE), ValueState::Ready(CellValue::DateTime(typed)));
        let display = source.date_time_cell_presentation(row, DUE).unwrap();
        assert_eq!(display.caption, "Overdue");
        assert_eq!(display.severity, Severity::Error);
        assert!(!display.subdued);
        assert_eq!(model.borrow().draft(id).unwrap().notes, "Retain notes");
        assert_eq!(model.borrow().draft(id).unwrap().due, NaiveDate::from_ymd_opt(2026, 11, 25).unwrap());
        assert_eq!(model.borrow().counts().overdue, 3);

        model.borrow_mut().filter(|filter| filter.query = "asdasd".into());
        source.drain_invalidation_events();
        assert!(!source.commit_cell(row, DUE, CellValue::DateTime(typed)));
        assert!(source.date_time_cell_presentation(row, DUE).is_none());

        model.borrow_mut().filter(|filter| filter.query.clear());
        source.drain_invalidation_events();
        assert_eq!(source.read_cell(row, DUE), ValueState::Ready(CellValue::DateTime(typed)));
    }
}
