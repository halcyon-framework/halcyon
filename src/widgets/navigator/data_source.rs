//! Optional hierarchical row mapping layered on the existing [`DataSource`] (HAL310).
//!
//! Default methods preserve a flat collection. The Navigator explicitly queries these
//! methods; they install no observer, navigation host or location resolver.

use std::{cell::RefCell, rc::Rc};

use crate::{
    model::navigation_host::NavigationEntry,
    widgets::tabular_view::{
        data_adapter::{DataSource, Extent, OrderAccess},
        row::RowId,
    },
};

/// A location-scoped source resolved and owned by the application/DataLayer.
pub type NavigatorDataSourceHandle = Rc<RefCell<dyn NavigatorDataSource>>;

// HAL310 §22 extends the delivered tabular source at the Navigator adapter boundary.
/// Optional hierarchy extension of the existing [`DataSource`] row interface.
///
/// An empty implementation supplies flat defaults. The source remains authoritative
/// for row identities/order/content. Methods return data only; they do not navigate,
/// mount widgets, publish dirty state or subscribe the Navigator to application changes.
pub trait NavigatorDataSource: DataSource {
    /// Maps an item to its complete semantic destination, or `None` for a flat item.
    ///
    /// Returning an entry authorizes only intent emission. The application executes
    /// that intent through the bound context's guard before projecting any new source.
    fn navigation_entry(&self, _row: RowId) -> Option<NavigationEntry> {
        None
    }

    /// Offers a finite enumerable oracle solely for an explicit Select All operation.
    ///
    /// The default admits the legacy slice only when its length equals an Exact extent.
    /// Windowed sources can explicitly override this method, or keep Select All
    /// unavailable. Normal viewport, movement and range operations never call it.
    fn selection_order(&self) -> Option<&[RowId]> {
        match (self.order_access(), self.extent()) {
            (OrderAccess::LegacySnapshot, Extent::Exact(count)) => {
                let rows = self.row_ids();
                (rows.len() == count).then_some(rows)
            }
            _ => None,
        }
    }
}
