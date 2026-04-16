// RFC-HAL-312 §8.1: Severity Column Rendering

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::math::RectF;
use crate::core::paint::Color;
use crate::core::widget::PaintContext;
use crate::widgets::list_view::{CellPainter, DefaultCellPainter};
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::{CellValue, ValueState};
use crate::widgets::tabular_view::row::RowId;

use super::data_source::SeverityLookup;
use super::types::EventLogLevel;

/// Paints the severity column as a colored indicator and delegates all other
/// columns to `DefaultCellPainter`.
pub struct SeverityPainter {
    severity_column: ColumnId,
    lookup: Rc<RefCell<dyn SeverityLookup>>,
    default: DefaultCellPainter,
}

impl SeverityPainter {
    pub fn new(severity_column: ColumnId, lookup: Rc<RefCell<dyn SeverityLookup>>) -> Self {
        Self {
            severity_column,
            lookup,
            default: DefaultCellPainter,
        }
    }

    fn level_color(level: EventLogLevel) -> Color {
        match level {
            EventLogLevel::Trace    => Color::from_hex(0x7F8C8D), // muted gray
            EventLogLevel::Debug    => Color::from_hex(0x95A5A6), // lighter gray
            EventLogLevel::Info     => Color::from_hex(0x3498DB), // blue
            EventLogLevel::Warning  => Color::from_hex(0xF39C12), // amber
            EventLogLevel::Error    => Color::from_hex(0xE74C3C), // red
            EventLogLevel::Critical => Color::from_hex(0xE74C3C), // red (filled + bold in Phase 2)
        }
    }
}

impl CellPainter for SeverityPainter {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        column_id: ColumnId,
        value: ValueState<CellValue>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        if column_id != self.severity_column {
            self.default.paint_cell(
                cx, rect, row_id, column_id, value, selected, font_size, text_padding,
            );
            return;
        }

        // Severity column: render an indicator shape centered in the cell.
        let Some(level) = self.lookup.borrow().level_for_row(row_id) else {
            return;
        };
        let color = Self::level_color(level);

        // PaintSink only supports push_rect. Shapes are differentiated by size + color.
        // Trace/Debug/Info: small 6x6 square. Warning: 8x8 square. Error/Critical: 10x10 square.
        let cx_center = rect.x + rect.width / 2.0;
        let cy_center = rect.y + rect.height / 2.0;

        let size = match level {
            EventLogLevel::Trace | EventLogLevel::Debug | EventLogLevel::Info => 6.0_f32,
            EventLogLevel::Warning => 8.0_f32,
            EventLogLevel::Error | EventLogLevel::Critical => 10.0_f32,
        };
        let indicator = RectF::new(cx_center - size / 2.0, cy_center - size / 2.0, size, size);
        cx.scene.push_rect(indicator, color, 2, None);
    }
}
