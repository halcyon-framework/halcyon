// RFC-HAL-310 S5: CardPainter delegate for custom card rendering.

use crate::core::math::RectF;
use crate::core::widget::PaintContext;
use crate::widgets::tabular_view::data_adapter::DataSource;
use crate::widgets::tabular_view::row::RowId;

/// Consumer-provided delegate for painting card contents.
///
/// Navigator paints card chrome (background, border).
/// CardPainter paints the interior.
pub trait CardPainter {
    fn paint_card(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        selected: bool,
        hovered: bool,
        data: &dyn DataSource,
    );
}
