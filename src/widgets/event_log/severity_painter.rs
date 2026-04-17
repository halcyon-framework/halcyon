// SPEC-HAL-312 §8.1: Severity Column Rendering
// SPEC-HAL-312A §6: Expansion-aware rendering (detail panel, separator)

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::math::RectF;
use crate::core::paint::Color;
use crate::core::widget::PaintContext;
use crate::widgets::list_view::{CellPainter, DefaultCellPainter};
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::{CellValue, ValueState};
use crate::widgets::tabular_view::row::RowId;

use super::data_source::{EventLogDataSource, SeverityLookup};
use super::types::EventLogLevel;

/// Paints all EventLog cells with expansion awareness.
///
/// SPEC-HAL-312A §6:
/// - Collapsed row: severity indicator on severity column, text on others.
/// - Expanded row: header content in the top `collapsed_height` portion;
///   detail text in the bottom portion of the message column only; thin
///   subtle separator at the collapse boundary.
///
/// INV-312A-EXACT-HEIGHT: The split point (collapsed_height) is a config
/// constant — no measurement, no width-dependent computation.
/// FORBID-312A-PAINT-TIME-STATE: Only reads from the source — never mutates.
pub struct EventLogCellPainter {
    severity_column: ColumnId,
    timestamp_column: ColumnId,
    source_column: ColumnId,
    message_column: ColumnId,
    source: Rc<RefCell<EventLogDataSource>>,
    default: DefaultCellPainter,
}

impl EventLogCellPainter {
    pub fn new(
        severity_column: ColumnId,
        timestamp_column: ColumnId,
        source_column: ColumnId,
        message_column: ColumnId,
        source: Rc<RefCell<EventLogDataSource>>,
    ) -> Self {
        Self {
            severity_column,
            timestamp_column,
            source_column,
            message_column,
            source,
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
            EventLogLevel::Critical => Color::from_hex(0xE74C3C), // red (filled + bold in later phase)
        }
    }

    /// Paint the severity indicator (colored square) centered in the given rect.
    fn paint_severity_indicator(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        level: EventLogLevel,
    ) {
        let color = Self::level_color(level);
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

impl CellPainter for EventLogCellPainter {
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
        // Single borrow of source: extract everything needed for this cell.
        let source = self.source.borrow();
        let expanded = source.is_expanded(row_id);
        let collapsed_h = source.collapsed_height();
        let level = source.level_for_row(row_id);

        // Header rect: where the collapsed-style content paints.
        // When collapsed, header_rect == rect (full cell).
        // When expanded, header_rect is the top collapsed_h portion.
        let header_rect = if expanded {
            RectF::new(rect.x, rect.y, rect.width, collapsed_h)
        } else {
            rect
        };

        // -------- Header content --------
        if column_id == self.severity_column {
            if let Some(level) = level {
                self.paint_severity_indicator(cx, header_rect, level);
            }
        } else if column_id == self.timestamp_column
            || column_id == self.source_column
            || column_id == self.message_column
        {
            // Delegate to DefaultCellPainter with the header sub-rect.
            // DefaultCellPainter vertically centers text within the rect.height,
            // so passing header_rect correctly places the text in the top portion.
            //
            // Drop the source borrow before delegation: DefaultCellPainter does
            // not access our source, but this keeps the borrow scope minimal.
            drop(source);
            self.default.paint_cell(
                cx,
                header_rect,
                row_id,
                column_id,
                value,
                selected,
                font_size,
                text_padding,
            );

            // Re-borrow for detail rendering (message column only).
            if expanded && column_id == self.message_column {
                let source = self.source.borrow();
                if let Some(detail) = source.detail_for_row(row_id) {
                    let detail_rect = RectF::new(
                        rect.x,
                        rect.y + collapsed_h,
                        rect.width,
                        rect.height - collapsed_h,
                    );
                    let detail_color = cx.theme.colors.typography.secondary;
                    let run = cx.text_engine.shape(detail, font_size);
                    // Top-aligned with a small vertical padding matching text_padding.
                    let text_y = detail_rect.y + text_padding;
                    cx.text_engine.draw(
                        &run,
                        detail_rect.x + text_padding,
                        text_y,
                        detail_color,
                        cx.scene,
                    );
                }
            }
        }

        // -------- Separator line at collapse boundary --------
        // Drawn per-cell; each cell's horizontal segment joins with its neighbors
        // to form a continuous line across the row (clip is this cell's rect).
        if expanded {
            // Physical pixel thickness: scale_factor inverse gives device pixel size.
            let sf = cx.scene.scale_factor();
            let phys_px = 1.0 / sf;
            let sep_y = rect.y + collapsed_h;
            let sep_rect = RectF::new(rect.x, sep_y, rect.width, phys_px);
            let sep_color = cx.theme.colors.borders.subtle;
            cx.scene.push_rect(sep_rect, sep_color, 1, None);
        }
    }
}
