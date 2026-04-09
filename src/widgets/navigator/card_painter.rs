// RFC-HAL-310 S5: CardPainter delegate for custom card rendering.

use crate::core::math::RectF;
use crate::core::widget::PaintContext;
use crate::widgets::tabular_view::data_adapter::DataSource;
use crate::widgets::tabular_view::row::RowId;

/// Consumer-provided delegate for painting item content.
///
/// Navigator paints interaction overlays (hover, selection,
/// focus ring). CardPainter owns ALL item visuals — background,
/// icon, text, borders, whatever the consumer wants.
///
/// `rect` is the full item rect. The painter has complete
/// control over what to draw within it.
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
