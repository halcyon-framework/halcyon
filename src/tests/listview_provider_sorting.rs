use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::widgets::list_view::ListView;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::data_adapter::{
    AppliedSortSnapshot, BaselineOrderId, CellCapabilities, CellValue, DataAdapter, DataInvalidationEvent,
    DataSource, Extent, OrderAccess, OrderRevision, OrderWindow, OrderWindowRequest,
    SortCapability, SortExactness, SortKey, SortOperation, SortRequest, SortRequestOutcome,
    SortSpec, SortTerm, UniverseMode, ValueState,
};
use crate::widgets::tabular_view::intents::SortDirection;
use crate::widgets::tabular_view::row::RowId;

const ROWS: usize = 1_000_000;

struct WindowedSortSource {
    column: ColumnId,
    snapshot: AppliedSortSnapshot,
    events: Vec<DataInvalidationEvent>,
    max_requested: Rc<Cell<usize>>,
}

impl WindowedSortSource {
    fn new(column: ColumnId, max_requested: Rc<Cell<usize>>) -> Self {
        Self {
            column,
            snapshot: AppliedSortSnapshot {
                spec: SortSpec::baseline(BaselineOrderId::new("test.baseline")),
                exactness: SortExactness::Exact,
                order_revision: OrderRevision(1),
            },
            events: Vec::new(),
            max_requested,
        }
    }

    fn resolve(&self, operation: SortOperation) -> SortSpec {
        let mut spec = self.snapshot.spec.clone();
        match operation {
            SortOperation::CycleReplace(key) => {
                spec.terms = match spec.terms.first() {
                    Some(term) if term.key == key && term.direction == SortDirection::Ascending => {
                        vec![SortTerm::new(key, SortDirection::Descending)]
                    }
                    Some(term)
                        if term.key == key && term.direction == SortDirection::Descending =>
                    {
                        Vec::new()
                    }
                    _ => vec![SortTerm::new(key, SortDirection::Ascending)],
                };
            }
            SortOperation::CycleAdditive(key) => {
                if let Some(term) = spec.terms.iter_mut().find(|term| term.key == key) {
                    term.direction = term.direction.toggle();
                } else {
                    spec.terms
                        .push(SortTerm::new(key, SortDirection::Ascending));
                }
            }
            SortOperation::ClearToBaseline(baseline) => spec = SortSpec::baseline(baseline),
            SortOperation::ApplySpec(restored) => spec = restored,
            SortOperation::SetDirection {
                key,
                direction,
                additive,
            } => {
                if !additive {
                    spec.terms.clear();
                }
                spec.terms.push(SortTerm::new(key, direction));
            }
            SortOperation::RemoveTerm(key) => spec.terms.retain(|term| term.key != key),
            SortOperation::CancelPending(_) => {}
        }
        spec
    }
}

impl DataSource for WindowedSortSource {
    fn order_access(&self) -> OrderAccess {
        OrderAccess::Windowed
    }

    fn order_revision(&self) -> OrderRevision {
        self.snapshot.order_revision
    }

    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        if request.revision != self.snapshot.order_revision {
            return ValueState::Error {
                error: Some("stale".to_string()),
            };
        }
        self.max_requested
            .set(self.max_requested.get().max(request.length));
        let descending = self
            .snapshot
            .spec
            .terms
            .first()
            .is_some_and(|term| term.direction == SortDirection::Descending);
        let end = request.start.saturating_add(request.length).min(ROWS);
        let row_ids = (request.start..end)
            .map(|ordinal| {
                let index = if descending {
                    ROWS - ordinal - 1
                } else {
                    ordinal
                };
                RowId::from_raw(index as u64 + 1)
            })
            .collect();
        ValueState::Ready(OrderWindow {
            revision: request.revision,
            start: request.start,
            row_ids,
        })
    }

    fn locate_row(&self, revision: OrderRevision, row_id: RowId) -> ValueState<Option<usize>> {
        if revision != self.snapshot.order_revision {
            return ValueState::Error {
                error: Some("stale".to_string()),
            };
        }
        let index = row_id.raw().checked_sub(1).map(|raw| raw as usize);
        let descending = self
            .snapshot
            .spec
            .terms
            .first()
            .is_some_and(|term| term.direction == SortDirection::Descending);
        ValueState::Ready(
            index
                .filter(|index| *index < ROWS)
                .map(|index| if descending { ROWS - index - 1 } else { index }),
        )
    }

    fn sort_capability(&self, key: &SortKey) -> SortCapability {
        if *key == SortKey::Column(self.column) {
            SortCapability::exact()
        } else {
            SortCapability::Unsupported
        }
    }

    fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        Some(self.snapshot.clone())
    }

    fn request_sort(&mut self, request: SortRequest) -> SortRequestOutcome {
        let spec = self.resolve(request.operation);
        if spec != self.snapshot.spec {
            self.snapshot.spec = spec;
            self.snapshot.order_revision = OrderRevision(self.snapshot.order_revision.0 + 1);
            self.events.push(DataInvalidationEvent::BaseOrderReplaced);
        }
        SortRequestOutcome::Applied {
            request_id: request.request_id,
            snapshot: self.snapshot.clone(),
        }
    }

    fn extent(&self) -> Extent {
        Extent::Exact(ROWS)
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }

    fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::Int(row.raw() as i64 - 1))
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.events)
    }
}

#[test]
fn million_row_listview_keeps_only_bounded_order_window() {
    let column = ColumnId::from_raw(91_001);
    let max_requested = Rc::new(Cell::new(0));
    let source = WindowedSortSource::new(column, max_requested.clone());
    let mut list = ListView::new(source);
    list.add_column_raw("Index", Column::with_id(column, 100.0));

    assert_eq!(list.row_count(), ROWS);
    let mut adapter = list.adapter_mut();
    assert!(adapter.cached_row_ids().is_empty());
    let window = adapter.fetch_order_window(500_000, 41).unwrap();
    assert_eq!(window.row_ids.len(), 41);
    assert_eq!(adapter.cached_order_window().unwrap().row_ids.len(), 41);
    assert_eq!(max_requested.get(), 41);
}

#[test]
fn provider_cycle_replaces_order_and_preserves_row_identity_selection() {
    let column = ColumnId::from_raw(91_002);
    let source = WindowedSortSource::new(column, Rc::new(Cell::new(0)));
    let mut list = ListView::new(source);
    list.add_column_raw("Index", Column::with_id(column, 100.0));
    let core = list.test_core_weak().upgrade().expect("core remains alive");
    let selected = RowId::from_raw(123_457);
    core.borrow_mut().action_select_row(selected);
    let initial_epoch = core.borrow().cms.hts().base_row_order_epoch();

    list.request_sort(SortOperation::CycleReplace(SortKey::Column(column)));
    assert_eq!(
        list.applied_sort().unwrap().spec.terms[0].direction,
        SortDirection::Ascending
    );

    list.request_sort(SortOperation::CycleReplace(SortKey::Column(column)));
    assert_eq!(
        list.applied_sort().unwrap().spec.terms[0].direction,
        SortDirection::Descending
    );
    let first = list.adapter_mut().fetch_order_window(0, 1).unwrap();
    assert_eq!(first.row_ids, vec![RowId::from_raw(ROWS as u64)]);

    list.request_sort(SortOperation::CycleReplace(SortKey::Column(column)));
    assert!(list.applied_sort().unwrap().spec.terms.is_empty());
    assert!(core.borrow().selection.is_selected(selected));
    assert_eq!(
        core.borrow().cms.hts().base_row_order_epoch(),
        initial_epoch + 3
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RevisionBreak {
    None,
    Query,
    Locate,
    Window,
}

/// Controlled provider testimony exercises the actual adapter/Core synchronization boundary.
struct RemovalSource {
    rows: Vec<RowId>,
    revision: Cell<u64>,
    events: Vec<DataInvalidationEvent>,
    answer: ValueState<Option<RowId>>,
    location: Option<ValueState<Option<usize>>>,
    window: Option<ValueState<OrderWindow>>,
    drift: RevisionBreak,
    queries: Rc<Cell<usize>>,
}

impl RemovalSource {
    fn new() -> Self {
        Self {
            rows: (1..=4).map(RowId::from_raw).collect(),
            revision: Cell::new(1),
            events: Vec::new(),
            answer: ValueState::Missing,
            location: None,
            window: None,
            drift: RevisionBreak::None,
            queries: Rc::new(Cell::new(0)),
        }
    }
    fn replace(&mut self, rows: &[u64], dead: &[u64]) {
        self.rows = rows.iter().copied().map(RowId::from_raw).collect();
        self.revision.set(self.revision.get() + 1);
        self.events.push(DataInvalidationEvent::BaseOrderReplaced);
        if !dead.is_empty() {
            self.events.push(DataInvalidationEvent::RowsRemoved {
                rows: dead.iter().copied().map(RowId::from_raw).collect(),
            });
        }
    }
    fn drift_at(&self, phase: RevisionBreak) {
        if self.drift == phase {
            self.revision.set(self.revision.get() + 1);
        }
    }
}

impl DataSource for RemovalSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }
    fn order_revision(&self) -> OrderRevision {
        OrderRevision(self.revision.get())
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Live
    }
    fn read_cell(&self, row: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::Int(row.raw() as i64))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.events)
    }
    fn removal_neighbor(
        &self,
        revision: OrderRevision,
        removed: RowId,
    ) -> ValueState<Option<RowId>> {
        assert_eq!(removed, RowId::from_raw(1));
        assert_eq!(revision, self.order_revision());
        self.queries.set(self.queries.get() + 1);
        self.drift_at(RevisionBreak::Query);
        self.answer.clone()
    }
    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision() {
            return ValueState::Missing;
        }
        self.drift_at(RevisionBreak::Locate);
        self.location
            .clone()
            .unwrap_or_else(|| ValueState::Ready(self.rows.iter().position(|r| *r == row)))
    }
    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        if request.revision != self.order_revision() {
            return ValueState::Missing;
        }
        self.drift_at(RevisionBreak::Window);
        self.window.clone().unwrap_or_else(|| {
            ValueState::Ready(OrderWindow {
                revision: request.revision,
                start: request.start,
                row_ids: self
                    .rows
                    .iter()
                    .skip(request.start)
                    .take(request.length)
                    .copied()
                    .collect(),
            })
        })
    }
}

// Deliberately omit removal_neighbor: existing legacy providers retain the truthful default.
struct DefaultRemovalSource(RemovalSource);
impl DataSource for DefaultRemovalSource {
    fn row_ids(&self) -> &[RowId] {
        self.0.row_ids()
    }
    fn extent(&self) -> Extent {
        self.0.extent()
    }
    fn mode(&self) -> UniverseMode {
        self.0.mode()
    }
    fn read_cell(&self, row: RowId, col: ColumnId) -> ValueState<CellValue> {
        self.0.read_cell(row, col)
    }
    fn capabilities(&self, row: RowId, col: ColumnId) -> CellCapabilities {
        self.0.capabilities(row, col)
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        self.0.drain_invalidation_events()
    }
}

#[test]
fn provider_removal_default_missing_does_not_infer_a_local_neighbor() {
    let source = DefaultRemovalSource(RemovalSource::new());
    assert_eq!(
        source.removal_neighbor(OrderRevision(1), RowId::from_raw(1)),
        ValueState::Missing
    );
    let mut list = ListView::new(source);
    let core = list.test_core_weak().upgrade().unwrap();
    core.borrow_mut().action_select_row(RowId::from_raw(1));
    list.adapter_mut().source_mut().0.replace(&[2, 3, 4], &[1]);
    list.refresh_visible_cells();
    assert_eq!(list.focused_row(), None);
    assert_eq!(list.selection_count(), 0);
}

#[test]
fn provider_removal_preserves_hidden_selection_and_recovers_only_valid_focus_without_callback() {
    let mut list = ListView::new(RemovalSource::new());
    let core = list.test_core_weak().upgrade().unwrap();
    let r = RowId::from_raw;
    core.borrow_mut().action_select_row(r(4));
    core.borrow_mut().action_toggle_row(r(1));
    list.adapter_mut().source_mut().replace(&[2, 3], &[]); // Both selected identities are alive but hidden.
    list.refresh_visible_cells();
    assert_eq!(list.selection_count(), 2);
    let focus = list.focused_row();
    let calls = Rc::new(Cell::new(0));
    let c = calls.clone();
    list.set_focused_row_callback(move |_| c.set(c.get() + 1));
    {
        let mut state = core.borrow_mut();
        state.selection.set_interaction_model(
            crate::core::ordered_selection::SelectionInteractionModel::Transactional,
        );
        state.selection.begin_transaction();
    }
    {
        let mut adapter = list.adapter_mut();
        let source = adapter.source_mut();
        source.answer = ValueState::Ready(Some(r(2)));
        source.replace(&[2, 3], &[1, 1]);
    }
    list.refresh_visible_cells();
    assert_eq!(list.focused_row(), Some(r(2)));
    assert_eq!(list.selection_count(), 1);
    let mut state = core.borrow_mut();
    assert_eq!(state.selection.selected_keys, HashSet::from([r(4)]));
    assert_eq!(
        state.selection.anchor_key,
        Some(r(4)),
        "living anchor is preserved"
    );
    assert!(state.selection.is_transaction_active());
    assert!(state.selection.cancel_transaction());
    assert_eq!(state.selection.selected_keys, HashSet::from([r(4)]));
    assert_eq!(
        calls.get(),
        0,
        "data synchronization has no routed-event callback lane"
    );
    assert!(focus.is_some());
}

#[test]
fn provider_removal_refuses_unavailable_stale_dead_and_unprojected_testimony() {
    let r = RowId::from_raw;
    let refused = [
        ValueState::Missing,
        ValueState::Ready(None),
        ValueState::Pending,
        ValueState::Denied {
            reason: Some("denied".into()),
        },
        ValueState::Error {
            error: Some("unavailable".into()),
        },
        ValueState::Ready(Some(r(1))),
        ValueState::Ready(Some(r(9))),
    ];
    let mut cases: Vec<_> = refused
        .into_iter()
        .map(|answer| (answer, RevisionBreak::None, None, None))
        .collect();
    for drift in [
        RevisionBreak::Query,
        RevisionBreak::Locate,
        RevisionBreak::Window,
    ] {
        cases.push((ValueState::Ready(Some(r(2))), drift, None, None));
    }
    for location in [
        ValueState::Missing,
        ValueState::Pending,
        ValueState::Ready(None),
        ValueState::Denied { reason: None },
        ValueState::Error { error: None },
    ] {
        cases.push((
            ValueState::Ready(Some(r(2))),
            RevisionBreak::None,
            Some(location),
            None,
        ));
    }
    for window in [
        ValueState::Missing,
        ValueState::Pending,
        ValueState::Ready(OrderWindow {
            revision: OrderRevision(999),
            start: 0,
            row_ids: vec![r(2)],
        }),
        ValueState::Ready(OrderWindow {
            revision: OrderRevision(2),
            start: 1,
            row_ids: vec![r(2)],
        }),
        ValueState::Ready(OrderWindow {
            revision: OrderRevision(2),
            start: 0,
            row_ids: vec![r(3)],
        }),
    ] {
        cases.push((
            ValueState::Ready(Some(r(2))),
            RevisionBreak::None,
            None,
            Some(window),
        ));
    }
    for (index, (answer, drift, location, window)) in cases.into_iter().enumerate() {
        let mut list = ListView::new(RemovalSource::new());
        let core = list.test_core_weak().upgrade().unwrap();
        core.borrow_mut().action_select_row(r(1));
        {
            let mut adapter = list.adapter_mut();
            let source = adapter.source_mut();
            source.replace(&[2, 3, 4], &[1]);
            source.answer = answer;
            source.drift = drift;
            source.location = location;
            source.window = window;
        }
        list.refresh_visible_cells();
        assert_eq!(list.focused_row(), None, "refused testimony case {index}");
        assert_eq!(list.selection_count(), 0, "confirmed death case {index}");
    }
    let mut adapter = DataAdapter::new(RemovalSource::new());
    adapter.source_mut().revision.set(2); // Source moved without an adopted invalidation.
    adapter.source_mut().answer = ValueState::Ready(Some(r(2)));
    assert_eq!(adapter.removal_neighbor(r(1), &HashSet::from([r(1)])), None);
    assert_eq!(
        adapter.source().queries.get(),
        0,
        "stale revision refuses before asking"
    );
}
