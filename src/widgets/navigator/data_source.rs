//! Optional hierarchical row mapping layered on the existing [`DataSource`] (HAL310).
//!
//! Default methods preserve a flat collection. The Navigator explicitly queries these
//! methods; they install no observer, navigation host or location resolver.

use crate::{
    model::navigation_host::NavigationNodeId,
    widgets::tabular_view::{data_adapter::DataSource, row::RowId},
};

// SPEC-HAL-310 INV-310-0 (draft) extends the tabular source at the Navigator adapter boundary.
/// Optional hierarchy extension of the existing [`DataSource`] row interface.
///
/// An empty implementation supplies flat defaults. The source remains authoritative
/// for row identities/order/content. Methods return data only; they do not navigate,
/// mount widgets, publish dirty state or subscribe the Navigator to application changes.
pub trait NavigatorDataSource: DataSource {
    /// Maps the supplied `_row` to an optional navigable node; the default is `None`.
    ///
    /// Enter/text i or a detected double Down can apply that node to the caller's bound
    /// host when navigation is enabled. Returning a node is not navigation acceptance.
    fn navigation_node(&self, _row: RowId) -> Option<NavigationNodeId> {
        None
    }

    /// Returns IDs for `_location` when the bound host's observed location changes.
    ///
    /// The default ignores location and copies the full `row_ids` slice. Binding alone
    /// performs no initial query; ordinary Layout/invalidation still use full `row_ids`.
    fn items_at(&self, _location: NavigationNodeId) -> Vec<RowId> {
        self.row_ids().to_vec()
    }
}
