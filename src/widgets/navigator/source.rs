//! The single Navigator-local provider client and revision-scoped viewport cache.

use std::collections::HashSet;

use crate::{
    core::ordered_selection::{OrderedIndex, OrderedSelectionState},
    widgets::tabular_view::{
        data_adapter::{DataInvalidationEvent, Extent, OrderRevision, OrderWindow, OrderWindowRequest, ValueState},
        row::RowId,
    },
};

use super::data_source::NavigatorDataSourceHandle;

const WINDOW_BATCH: usize = 256;

pub(crate) struct SourceBinding {
    pub source:   NavigatorDataSourceHandle,
    pub open:     bool,
    pub revision: OrderRevision,
    pub extent:   Extent,
    pub window:   Option<OrderWindow>,
    known_rows:   usize,
    requested:    Option<(usize, usize)>,
}

impl SourceBinding {
    pub fn new(source: NavigatorDataSourceHandle) -> Self {
        let revision = source.borrow().order_revision();
        let extent = source.borrow().extent();
        Self {
            source,
            open: true,
            revision,
            extent,
            window: None,
            known_rows: Self::lower_bound(extent),
            requested: None,
        }
    }

    fn lower_bound(extent: Extent) -> usize {
        match extent {
            Extent::Exact(count) | Extent::LowerBound(count) => count,
            Extent::Bounded { lower, .. } => lower,
            _ => 0,
        }
    }

    pub fn current(&self) -> bool {
        self.open && self.source.borrow().order_revision() == self.revision
    }

    pub fn count(&self) -> usize {
        match self.extent {
            Extent::Exact(count) => count,
            _ => self.known_rows,
        }
    }

    pub fn invalidate(&mut self) {
        self.window = None;
        self.requested = None;
    }

    pub fn install(&mut self, source: NavigatorDataSourceHandle) {
        assert!(!self.open, "HAL310 source installation requires a closed content gate");
        self.source = source;
        self.revision = self.source.borrow().order_revision();
        self.extent = self.source.borrow().extent();
        self.known_rows = Self::lower_bound(self.extent);
        self.invalidate();
    }

    pub fn refresh(&mut self) -> bool {
        let source = self.source.borrow();
        let revision = source.order_revision();
        let extent = source.extent();
        drop(source);

        if revision == self.revision && extent == self.extent {
            return false;
        }

        self.revision = revision;
        self.extent = extent;
        self.known_rows = Self::lower_bound(extent);
        self.invalidate();
        true
    }

    pub fn poll(&mut self) -> Vec<DataInvalidationEvent> {
        let events = self.source.borrow_mut().drain_invalidation_events();
        if !events.is_empty() {
            self.invalidate();
        }
        events
    }

    // A window is only testimony for its exact request and revision. Partial Ready
    // windows are useful for display, but never satisfy a partially resolved action.
    fn read_window(&self, start: usize, length: usize) -> Option<OrderWindow> {
        if !self.current() {
            return None;
        }

        let source = self.source.borrow();
        let mut rows = Vec::new();
        let mut unique = HashSet::new();
        while rows.len() < length {
            let next = start.checked_add(rows.len())?;
            if matches!(self.extent, Extent::Exact(count) if next >= count) {
                break;
            }

            let requested = (length - rows.len()).min(WINDOW_BATCH);
            let ValueState::Ready(window) = source.order_window(OrderWindowRequest {
                revision: self.revision,
                start:    next,
                length:   requested,
            }) else {
                return None;
            };

            if window.revision != self.revision || window.start != next || window.row_ids.len() > requested {
                return None;
            }

            let end = next.checked_add(window.row_ids.len())?;
            if matches!(self.extent, Extent::Exact(count) if end > count) || window.row_ids.iter().any(|row| !unique.insert(*row)) {
                return None;
            }

            let short = window.row_ids.len() < requested;
            rows.extend(window.row_ids);
            if short {
                break;
            }
        }

        if source.order_revision() != self.revision {
            return None;
        }

        Some(OrderWindow {
            revision: self.revision,
            start,
            row_ids: rows,
        })
    }

    pub fn prepare(&mut self, start: usize, length: usize) {
        if !self.open {
            return;
        }

        self.refresh();
        if self.requested == Some((start, length)) {
            return;
        }

        let window = self.read_window(start, length);
        if let Some(window) = &window
            && !window.row_ids.is_empty()
        {
            self.known_rows = self.known_rows.max(window.start.saturating_add(window.row_ids.len()));
        }
        self.window = window;
        self.requested = Some((start, length));
    }

    pub fn row_at(&self, ordinal: usize) -> Option<RowId> {
        if !self.current() {
            return None;
        }

        if let Some(window) = &self.window {
            if let Some(row) = ordinal.checked_sub(window.start).and_then(|offset| window.row_ids.get(offset)) {
                return Some(*row);
            }
        }

        self.read_window(ordinal, 1)?.row_ids.first().copied()
    }

    // Keep confirmed order absence distinct from unavailable or incoherent testimony.
    fn locate_optional(&self, row: RowId) -> Option<Option<usize>> {
        if !self.current() {
            return None;
        }

        let ValueState::Ready(location) = self.source.borrow().locate_row(self.revision, row) else {
            return None;
        };
        if let Some(ordinal) = location
            && self.row_at(ordinal) != Some(row)
        {
            return None;
        }

        self.current().then_some(location)
    }

    pub fn locate(&self, row: RowId) -> Option<usize> {
        self.locate_optional(row).flatten()
    }

    pub fn confirm_ordinal(&mut self, ordinal: usize) -> bool {
        let previous = self.count();
        self.known_rows = self.known_rows.max(ordinal.saturating_add(1));
        self.count() != previous
    }

    pub fn entry(&self, row: RowId) -> Option<crate::model::navigation_host::NavigationEntry> {
        self.locate(row)?;
        let entry = self.source.borrow().navigation_entry(row);
        self.current().then_some(entry).flatten()
    }

    pub fn selection_oracle(&self, selection: &OrderedSelectionState<RowId>, row: RowId, extend: bool) -> Option<SelectionOracle> {
        let target = self.locate(row)?;
        let mut anchor = target;
        if extend {
            if let Some(key) = selection.anchor_key.or(selection.focus_key) {
                anchor = self.locate(key)?;
            } else {
                let mut first = None;
                for key in selection.selected_keys_iter() {
                    if let Some(ordinal) = self.locate_optional(*key)? {
                        first = Some(first.map_or(ordinal, |previous: usize| previous.min(ordinal)));
                    }
                }
                anchor = first.unwrap_or(target);
            }
        }

        let start = anchor.min(target);
        let end = anchor.max(target);
        let length = end.checked_sub(start)?.checked_add(1)?;
        let window = self.read_window(start, length)?;
        if window.row_ids.len() != length || !self.current() {
            return None;
        }

        let fallback_anchor = if extend && selection.anchor_key.is_none() && selection.focus_key.is_none() {
            Some(*window.row_ids.get(anchor - start)?)
        } else {
            None
        };

        Some(SelectionOracle {
            count: self.count().max(end.checked_add(1)?),
            start,
            rows: window.row_ids,
            fallback_anchor,
        })
    }

    pub fn select_all_oracle(&self) -> Option<SelectionOracle> {
        if !self.current() {
            return None;
        }

        let source = self.source.borrow();
        let Extent::Exact(count) = source.extent() else {
            return None;
        };
        let rows = source.selection_order()?;
        if rows.len() != count || rows.iter().copied().collect::<HashSet<_>>().len() != count || source.order_revision() != self.revision {
            return None;
        }

        Some(SelectionOracle {
            count,
            start: 0,
            rows: rows.to_vec(),
            fallback_anchor: None,
        })
    }
}

// Only the fully prepared action range is enumerable. No reducer call can trigger
// a provider request, accept half a range or mutate state before readiness is known.
pub(crate) struct SelectionOracle {
    pub count:           usize,
    pub start:           usize,
    pub rows:            Vec<RowId>,
    pub fallback_anchor: Option<RowId>,
}

impl OrderedIndex<RowId> for SelectionOracle {
    fn len(&self) -> usize {
        self.count
    }

    fn key_at(&self, index: usize) -> RowId {
        self.rows[index - self.start]
    }

    fn index_of(&self, key: RowId) -> Option<usize> {
        self.rows.iter().position(|row| *row == key).map(|offset| self.start + offset)
    }
}
