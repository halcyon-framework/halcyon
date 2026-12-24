//! Consumer-owned item rendering for the retained Navigator body (HAL310).
//!
//! The delegate receives item geometry and current interaction facts. It paints content
//! through the supplied PaintContext while the body retains the data-source read borrow.

use crate::{
    core::{math::RectF, widget::PaintContext},
    widgets::tabular_view::{data_adapter::DataSource, row::RowId},
};

/// Consumer delegate owning each supplied item's complete visual content.
///
/// Paint background, icons, text, borders, hover/selection and focus cues as needed.
/// The body supplies facts and geometry; it does not add ordinary item chrome for you.
/// Callbacks run while the source retains an immutable borrow, so they must not
/// reborrow the same source mutably through another handle.
pub trait ItemPainter {
    /// Paints `row_id` into the full supplied `rect` using the read-only `data` view.
    ///
    /// For ordinary items, `selected` is local selection membership, `hovered` marks the
    /// current hovered item, and `focused` requires row and container focus. Ghost calls
    /// instead supply `selected` true, `hovered` false and `focused` false. Ordinary calls
    /// cover visible rows plus overscan; the retained drag path can also paint all rows.
    /// Use the existing PaintContext/scene owners.
    fn paint_item(&self, cx: &mut PaintContext, rect: RectF, row_id: RowId, selected: bool, hovered: bool, focused: bool, data: &dyn DataSource);
}
