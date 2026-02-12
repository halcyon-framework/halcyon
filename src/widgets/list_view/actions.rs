use crate::core::event::Modifiers;
use crate::widgets::tabular_view::column::{ColumnId, ColumnScrollDomain};
use crate::widgets::tabular_view::data_adapter::DataSource;

use super::core::ListViewCore;

/// Actions emitted by ListView in response to user gestures.
pub enum ListViewAction {
    /// Toggle a column between PinnedLeft and Scrollable.
    ToggleColumnPin { column_id: ColumnId },
    /// Begin column drag-reorder from a header click.
    BeginColumnReorder { column_id: ColumnId },
}

/// Map a header pointer-down event to a column action.
///
/// This is the input mapping layer for header cell interactions.
/// Modifier-based gesture mapping is centralized here to resolve
/// precedence and avoid scattered modifier checks in widget code.
///
/// Precedence (first match wins):
/// 1. SHIFT+click → BeginColumnReorder
///
/// Returns None if no action matches the modifier combination.
pub fn map_header_click(modifiers: &Modifiers, column_id: ColumnId) -> Option<ListViewAction> {
    if modifiers.shift && !modifiers.ctrl && !modifiers.alt && !modifiers.meta {
        return Some(ListViewAction::BeginColumnReorder { column_id });
    }
    None
}

/// Resolve a ListView action against model state. Returns true if applied.
///
/// Only handles actions that mutate model state (column model, substrate).
/// Widget-local state transitions (e.g., BeginColumnReorder arming drag_state)
/// are handled by ListView directly after action dispatch.
pub fn resolve<S: DataSource>(action: &ListViewAction, core: &mut ListViewCore<S>) -> bool {
    match action {
        ListViewAction::ToggleColumnPin { column_id } => {
            let current = core
                .substrate
                .column_model()
                .get(*column_id)
                .map(|c| c.scroll_domain);
            let Some(current_domain) = current else {
                return false;
            };

            let new_domain = match current_domain {
                ColumnScrollDomain::PinnedLeft => ColumnScrollDomain::Scrollable,
                ColumnScrollDomain::Scrollable => ColumnScrollDomain::PinnedLeft,
                ColumnScrollDomain::PinnedRight => ColumnScrollDomain::Scrollable,
            };

            core.substrate
                .column_model_mut()
                .set_scroll_domain(*column_id, new_domain)
        }
        ListViewAction::BeginColumnReorder { .. } => false, // Widget-local state, not model mutation
    }
}
