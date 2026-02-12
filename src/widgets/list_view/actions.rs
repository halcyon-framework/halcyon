use crate::widgets::tabular_view::column::{ColumnId, ColumnScrollDomain};
use crate::widgets::tabular_view::data_adapter::DataSource;

use super::core::ListViewCore;

/// Actions emitted by ListView in response to user gestures.
pub enum ListViewAction {
    /// Toggle a column between PinnedLeft and Scrollable.
    ToggleColumnPin { column_id: ColumnId },
}

/// Resolve a ListView action. Returns true if applied.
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
    }
}
