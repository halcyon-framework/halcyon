//! Read-only severity painting over the shared entry source.
//!
//! Cell backgrounds/text remain with the existing default painter; mounted
//! detail TextBlock children paint their own content under the expansion owner.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{math::RectF, paint::Color, text_engine::GlyphRun, widget::PaintContext},
    widgets::{
        list_view::{CellPainter, DefaultCellPainter},
        tabular_view::{
            column::ColumnId,
            data_adapter::{CellValue, ValueState},
            row::RowId,
        },
    },
};

use super::{
    data_source::{EventLogDataSource, SeverityLookup},
    types::EventLogLevel,
};

/// Read-only severity decoration and default text-cell delegation for EventLog.
///
/// Paints a fixed-palette square in the configured severity column and delegates
/// the configured timestamp/source/message columns to DefaultCellPainter. Unknown
/// columns are ignored. The expansion callback adds only the severity band;
/// the mounted TextBlock child paints detail content.
pub struct EventLogCellPainter {
    severity_column:  ColumnId,
    timestamp_column: ColumnId,
    source_column:    ColumnId,
    message_column:   ColumnId,
    source:           Rc<RefCell<EventLogDataSource>>,
    default:          DefaultCellPainter,
}

impl EventLogCellPainter {
    /// Stores the provided column IDs and shared source without validating them.
    ///
    /// Cell queries use generated RowIds. The painter reads source severity and leaves
    /// entry mutation, expansion state and input to their existing owners.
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
            EventLogLevel::Trace => Color::from_hex(0x7F8C8D),    // muted gray
            EventLogLevel::Debug => Color::from_hex(0x95A5A6),    // lighter gray
            EventLogLevel::Info => Color::from_hex(0x3498DB),     // blue
            EventLogLevel::Warning => Color::from_hex(0xF39C12),  // amber
            EventLogLevel::Error => Color::from_hex(0xE74C3C),    // red
            EventLogLevel::Critical => Color::from_hex(0xE74C3C), // red
        }
    }

    // Shared square/band width in logical coordinates, selected only by severity.
    fn indicator_size(level: EventLogLevel) -> f32 {
        match level {
            EventLogLevel::Trace | EventLogLevel::Debug | EventLogLevel::Info => 6.0,
            EventLogLevel::Warning => 8.0,
            EventLogLevel::Error | EventLogLevel::Critical => 10.0,
        }
    }

    // Centre the existing fixed-size severity square within the supplied cell.
    fn paint_severity_indicator(&self, cx: &mut PaintContext, rect: RectF, level: EventLogLevel) {
        let color = Self::level_color(level);
        let cx_center = rect.x + rect.width / 2.0;
        let cy_center = rect.y + rect.height / 2.0;
        let size = Self::indicator_size(level);
        let indicator = RectF::new(cx_center - size / 2.0, cy_center - size / 2.0, size, size);

        cx.scene.push_rect(indicator, color, 3, None);
    }
}

impl CellPainter for EventLogCellPainter {
    /// Looks up current severity for a square, or delegates one of the three text columns.
    ///
    /// Drops its source borrow before default text painting. Unknown columns and
    /// severity rows without a current entry add no severity primitive.
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        column_id: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        // SPEC-HAL-312A FORBID-312A-PAINT-TIME-STATE (draft) leaves expansion state with the owner during cell paint.
        let source = self.source.borrow();
        let level = source.level_for_row(row_id);

        if column_id == self.severity_column {
            if let Some(level) = level {
                self.paint_severity_indicator(cx, rect, level);
            }
        } else if column_id == self.timestamp_column || column_id == self.source_column || column_id == self.message_column {
            // Release the read-only source borrow before delegated text painting.
            drop(source);
            self.default
                .paint_cell(cx, rect, row_id, column_id, value, shaped, selected, font_size, text_padding);
        }
    }

    /// Paints only the vertical severity band in the configured severity column.
    ///
    /// Uses the same fixed color/indicator width as the row square. Does not paint
    /// expanded detail text or mutate entry/expansion state.
    fn paint_expansion(&self, cx: &mut PaintContext, rect: RectF, row_id: RowId, column_id: ColumnId) {
        // Severity column: paint a vertical colored band spanning the expansion height.
        if column_id == self.severity_column {
            let source = self.source.borrow();

            if let Some(level) = source.level_for_row(row_id) {
                let color = Self::level_color(level);
                // Match indicator width from paint_severity_indicator, centered in column.
                let size = Self::indicator_size(level);
                let cx_center = rect.x + rect.width / 2.0;
                let band = RectF::new(cx_center - size / 2.0, rect.y, size, rect.height);

                cx.scene.push_rect(band, color, 5, None);
            }
        }
    }
}
