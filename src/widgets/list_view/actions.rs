//! Column-action mapping and model lowering used by the ListView facade.
//!
//! The facade qualifies header input and owns capture, persistence and invalidation.
//! These helpers construct an intent or apply the supported scroll-domain change.

use crate::{
    core::event::Modifiers,
    widgets::tabular_view::{
        column::{ColumnId, ColumnScrollDomain},
        data_adapter::DataSource,
    },
};

use super::core::ListViewCore;

/// Column intents interpreted by the [ListView](super::ListView) facade.
///
/// These values request a pin change or identify a header column for reorder arming.
/// They do not capture input, persist configuration or schedule layout by themselves.
pub enum ListViewAction {
    /// Switches `PinnedLeft` and `Scrollable`, and moves `PinnedRight` to `Scrollable`.
    ToggleColumnPin {
        /// Column identity whose scroll domain is requested to change.
        column_id: ColumnId,
    },

    /// Identifies a header column for facade-owned drag-reorder arming.
    ///
    /// Resolving this action alone does not mutate the column model.
    BeginColumnReorder {
        /// Column identity passed to the facade's reorder handling.
        column_id: ColumnId,
    },
}

/// Returns a `BeginColumnReorder` intent for the supplied column.
///
/// `_modifiers` is ignored and the result is always `Some`. The caller qualifies
/// the header, button, configuration, separator and pin regions before calling.
pub fn map_header_click(_modifiers: &Modifiers, column_id: ColumnId) -> Option<ListViewAction> {
    Some(ListViewAction::BeginColumnReorder { column_id })
}

/// Applies the current two-state pin toggle through `ListViewCore`.
///
/// Returns `false` for a missing column or `BeginColumnReorder`; otherwise returns
/// Core's changed flag. Persistence, layout scheduling and reorder/capture arming
/// remain with the facade.
pub fn resolve<S: DataSource>(action: &ListViewAction, core: &mut ListViewCore<S>) -> bool {
    match action {
        ListViewAction::ToggleColumnPin { column_id } => {
            let current = core.cms.hts().column_model().get(*column_id).map(|c| c.scroll_domain);

            let Some(current_domain) = current else {
                return false;
            };

            let new_domain = match current_domain {
                ColumnScrollDomain::PinnedLeft => ColumnScrollDomain::Scrollable,
                ColumnScrollDomain::Scrollable => ColumnScrollDomain::PinnedLeft,
                ColumnScrollDomain::PinnedRight => ColumnScrollDomain::Scrollable,
            };

            core.set_column_scroll_domain(*column_id, new_domain)
        }
        ListViewAction::BeginColumnReorder { .. } => false,
    }
}
