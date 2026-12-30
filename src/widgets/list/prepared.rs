//! HAL-114 §18: data and checked projection for the existing List owner.

#[cfg(test)]
mod tests;

use super::*;
use crate::{core::icon::IconId, widgets::readout::StatusMarkerPresentation};

pub(super) enum RowIndex {
    CountOnly(HashMap<RowId, usize>),
    Prepared(LogicalItemOrder),
}

/// Passive leading content; neither decoration creates an action or hit target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListDecoration {
    /// A registered stock icon.
    Icon(IconId),

    /// The same semantic/series mark used by a standalone StatusMarker.
    Status(StatusMarkerPresentation),
}

/// Prepared content for one stable row, with the List's uniform item height.
#[derive(Debug, Clone, PartialEq)]
pub struct ListItem {
    /// Full stable identity, independent of order or captions.
    pub id: RowId,

    /// Primary single-line caption.
    pub primary: String,

    /// Optional subordinate second line.
    pub secondary: Option<String>,

    /// Optional right-aligned reading, sharing the primary baseline.
    pub trailing: Option<String>,

    /// Optional passive leading mark.
    pub leading: Option<ListDecoration>,
}

impl ListItem {
    /// Own a row's identity and primary caption without implicit state.
    pub fn new(id: RowId, primary: impl Into<String>) -> Self {
        Self {
            id,
            primary: primary.into(),
            secondary: None,
            trailing: None,
            leading: None,
        }
    }
}

/// An atomic prepared-content refusal; previous content and state remain intact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ListContentError {
    /// The complete ordered offer repeats a full row identity.
    #[error("duplicate List row identity")]
    DuplicateIdentity,

    /// A content update or selection names an absent identity.
    #[error("unknown List row identity")]
    UnknownIdentity,

    /// A structural change must wait for the existing transaction to settle.
    #[error("List selection transaction is open")]
    TransactionOpen,

    /// The current selection mode, interaction model or availability forbids projection.
    #[error("List does not admit immediate single selection")]
    SelectionUnavailable,
}

/// Required ordinary invalidation for an accepted prepared projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListContentChange {
    /// No state, storage or presentation changed.
    Unchanged,

    /// Content changed under identical topology; only local paint is needed.
    Paint,

    /// Membership/order changed; ordinary layout refreshes the input projection.
    Layout,
}

impl List {
    /// Replace the complete prepared offer atomically (HAL-114 §18).
    ///
    /// The caller applies the returned ordinary invalidation. Selection/focus
    /// survive by identity only from a prior prepared collection. Entering from
    /// count-only content clears those former subjects, even if raw keys match.
    /// Callbacks never run during projection.
    ///
    /// ```
    /// use halcyon::{core::ordered_selection::SelectionMode, widgets::{list::{List, ListItem}, tabular_view::row::RowId}};
    /// let mut list = List::new(SelectionMode::Single);
    /// let row = RowId::from_raw(9007);
    /// list.set_items(vec![ListItem::new(row, "Local reservoir")]).unwrap();
    /// list.set_selected_item(Some(row)).unwrap();
    /// assert_eq!(list.item(0).unwrap().id, row);
    /// ```
    pub fn set_items(&mut self, items: Vec<ListItem>) -> Result<ListContentChange, ListContentError> {
        if self.items.as_ref() == Some(&items) {
            return Ok(ListContentChange::Unchanged);
        }

        let same_order = self.items.is_some() && self.row_ids.len() == items.len() && self.row_ids.iter().zip(&items).all(|(id, item)| *id == item.id);
        if same_order {
            self.items = Some(items);
            return Ok(ListContentChange::Paint);
        }

        // Validate and index a changed order once. This same immutable index is
        // shared with input snapshots; content-only updates retain its allocation.
        let order = LogicalItemOrder::new(items.iter().map(|item| LogicalItemId::new(item.id.raw()))).map_err(|_| ListContentError::DuplicateIdentity)?;

        if self.is_transaction_active() {
            return Err(ListContentError::TransactionOpen);
        }

        // Only a prior authored collection can identify surviving subjects.
        // Count-only keys belong to a different source, irrespective of equality.
        let (survivors, anchor, focus) = if self.items.is_some() {
            let selection = self.tabular.ordered_selection();
            let present = |id: RowId| order.index_of(LogicalItemId::new(id.raw())).is_some();
            let survivors = selection.selected_keys_iter().copied().filter(|id| present(*id)).collect();
            let anchor = selection.anchor_key().filter(|id| present(*id));
            let focus = self.tabular.focus_state().focused().filter(|cell| present(cell.row_id));

            (survivors, anchor, focus)
        } else {
            (Vec::new(), None, None)
        };
        self.clear_transient_content_state();
        self.tabular.clear_rows();
        self.row_ids = items.iter().map(|item| item.id).collect();
        self.row_index = RowIndex::Prepared(order);
        self.item_count = items.len();
        self.items = Some(items);
        for &id in &self.row_ids {
            self.tabular.add_row_with_height(id, self.item_height);
        }

        self.tabular.set_sorted_indices((0..self.item_count).collect());
        self.tabular
            .handle_intent(&TabularIntent::Selection(SelectionIntent::SetSelection { rows: survivors, anchor }));
        if focus.is_none() {
            self.tabular.handle_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));
        }

        self.visible_range = 0..0;

        Ok(ListContentChange::Layout)
    }

    /// Update one existing subject's content without rebuilding its order.
    pub fn update_item(&mut self, item: ListItem) -> Result<bool, ListContentError> {
        let index = self.row_id_to_index(item.id).ok_or(ListContentError::UnknownIdentity)?;
        let current = self
            .items
            .as_mut()
            .and_then(|items| items.get_mut(index))
            .ok_or(ListContentError::UnknownIdentity)?;
        if *current == item {
            return Ok(false);
        }

        *current = item;

        Ok(true)
    }

    /// Borrow authored data at a current ordinal, without a provider callback.
    pub fn item(&self, index: usize) -> Option<&ListItem> {
        self.items.as_ref()?.get(index)
    }

    /// Project one current row silently, without focus, scroll, activation or callback.
    pub fn set_selected_item(&mut self, row: Option<RowId>) -> Result<bool, ListContentError> {
        if self.disabled || self.selection_mode() != SelectionMode::Single || self.is_transactional() {
            return Err(ListContentError::SelectionUnavailable);
        }

        if row.is_some_and(|id| self.row_id_to_index(id).is_none()) {
            return Err(ListContentError::UnknownIdentity);
        }

        let selected = self.tabular.ordered_selection();
        if row.map_or(selected.is_selection_empty(), |id| selected.selection_count() == 1 && selected.is_selected(id)) {
            return Ok(false);
        }

        let intent = row.map_or(SelectionIntent::ClearSelection, |row_id| SelectionIntent::SelectRow { row_id });
        self.tabular.handle_intent(&TabularIntent::Selection(intent));

        Ok(true)
    }

    /// Receive the original identity from a real prepared-row selection request.
    pub fn set_on_choice(&mut self, callback: impl FnMut(RowId) + 'static) {
        self.on_choice = Some(Box::new(callback));
    }

    /// Receive the original identity from ordinary explicit activation.
    pub fn set_on_item_activated(&mut self, callback: impl FnMut(RowId) + 'static) {
        self.on_item_activated = Some(Box::new(callback));
    }

    pub(super) fn clear_transient_content_state(&mut self) {
        self.hovered_index = None;
        self.pressed_index = None;
        self.ctrl_click_handled_index = None;
        self.finalize_range_selection();
    }

    pub(super) fn fire_activation(&mut self, index: usize) {
        let identity = self.index_to_row_id(index);
        if let Some(callback) = &mut self.on_activate {
            callback(index);
        }

        if self.items.is_some()
            && let Some(id) = identity
            && let Some(callback) = &mut self.on_item_activated
        {
            callback(id);
        }
    }
}
