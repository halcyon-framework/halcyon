//! Cell-paint delegates for positioned ListView cell and expansion allocations.
//!
//! [`CellPainter`] receives supplied value state and an optional borrowed glyph
//! run; the caller owns preparation, clipping and valid paint/borrow context.
//! PM-016 governs prepared cell content for virtualized callers.
//!
//! [`DefaultCellPainter`] draws a supplied run directly. Without one it retains
//! the existing value-to-text and shaping fallback. Current ListViewBody custom
//! painter calls pass no run and hold an immutable shared-core borrow while
//! calling the delegate. Mutable core re-entry is therefore not available.

use crate::{
    core::{math::RectF, text_engine::GlyphRun, widget::PaintContext},
    widgets::tabular_view::{
        column::ColumnId,
        data_adapter::{CellValue, ValueState},
        row::RowId,
    },
};

mod caption;
mod value;
pub use caption::{CellCaptionInk, CellCaptionMark, CellCaptionPresentation};
pub use value::{ValueDirection, ValuePresentation, ValueTone};

// Display conversion used only by this painter's missing-run fallback.
// Realization-time content mappings remain with their existing owners.
pub(crate) fn cell_value_text(value: &ValueState<CellValue>) -> String {
    match value {
        ValueState::Ready(CellValue::String(s)) => s.clone(),
        ValueState::Ready(CellValue::Int(n)) => format!("{}", n),
        ValueState::Ready(CellValue::Float(f)) => format!("{:.2}", f),
        ValueState::Ready(CellValue::Bool(b)) => format!("{}", b),
        ValueState::Ready(CellValue::DateTime(value)) => crate::widgets::tabular_view::data_adapter::date_time_cell_text(*value),
        ValueState::Ready(CellValue::Null) => "\u{2014}".to_string(),
        ValueState::Pending => "...".to_string(),
        ValueState::Missing => String::new(),
        ValueState::Denied { .. } => "[denied]".to_string(),
        ValueState::Error { .. } => "[error]".to_string(),
    }
}

/// Delegate for painting supplied ListView cell content and expansion decoration.
///
/// `rect` is an already positioned allocation, not an installed clip.
/// The caller owns clipping and prepared, eligible content. Callbacks do not
/// acquire input, mounting or data-source authority; current body callbacks
/// retain an immutable core borrow. Resident editors keep their paint ownership.
///
/// Implement every requested column or delegate ordinary cases to
/// [`DefaultCellPainter`]. This interface does not replace CMS's ordinary
/// cell renderer.
pub trait CellPainter {
    /// Paints one supplied value in its positioned cell allocation.
    ///
    /// `row_id` and `column_id` identify the cell; `value` is owned supplied
    /// [`ValueState`], and `shaped` optionally borrows a prepared [`GlyphRun`].
    /// `selected` is the row's selection projection. The caller supplies
    /// `font_size` and `text_padding` for the delegate's rendering policy.
    ///
    /// The rectangle does not clip by itself. Use the supplied content within the
    /// caller's existing clip and phase/borrow boundaries; do not assume mutable
    /// shared-core access during a ListViewBody callback.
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
    );

    /// Paints optional decoration below a mounted expanded row's collapsed strip.
    ///
    /// ListViewBody calls this per current column allocation. The positioned
    /// `rect` does not install its own clip; caller clipping still applies.
    /// The provided implementation does nothing.
    fn paint_expansion(&self, _cx: &mut PaintContext, _rect: RectF, _row_id: RowId, _column_id: ColumnId) {}
}

/// Text implementation of [`CellPainter`].
///
/// Consumes the optional supplied run or uses its existing local text/shaping
/// fallback. It does not fetch a DataSource, install clipping or paint a cell
/// background. Use it directly or delegate ordinary columns from a custom painter.
pub struct DefaultCellPainter;

// Draw a prepared date caption with the current theme font (_font_size is unused).
// Selected color wins over subdued, then severity; clipping belongs to the caller.
pub(crate) fn paint_date_time_presentation(
    cx: &mut PaintContext,
    rect: RectF,
    presentation: &crate::engines::cell_source::DateTimeCellPresentation,
    selected: bool,
    _font_size: f32,
    text_padding: f32,
) {
    use crate::engines::cell_source::Severity;

    let font_size = cx.theme.typography.font_size;
    let color = if selected {
        cx.theme.colors.list.text_selected
    } else if presentation.subdued {
        cx.theme.colors.typography.secondary
    } else {
        match presentation.severity {
            Severity::Neutral => cx.theme.colors.list.text,
            Severity::Success => cx.theme.colors.semantic.success,
            Severity::Warning => cx.theme.colors.semantic.warning,
            Severity::Error => cx.theme.colors.semantic.error,
            Severity::Info => cx.theme.colors.semantic.info,
        }
    };

    let font = cx.theme.ui_value(font_size);
    let run = font.shape(cx.text_engine, &presentation.caption);
    let metrics = font.run_metrics(cx.text_engine, &run, None).expect("date value metrics");
    let text_y = rect.y
        + crate::core::text_engine::compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset)
        - metrics.ascent;

    cx.scene
        .push_text_with_backgrounds(&run, rect.x + text_padding, text_y, color, Vec::new(), 3, None);
}

impl CellPainter for DefaultCellPainter {
    /// Draws `shaped` unchanged when present, without formatting or reshaping `value`.
    ///
    /// With no run, converts the supplied value to text and shapes it using
    /// `font_size`. Selection chooses the theme's selected text color; baseline
    /// placement uses the run metrics and theme offset. Emits text at layer3 with
    /// `text_padding` at the leading edge, or at the trailing edge for numeric
    /// values in Dark. This adds neither a background nor a clip.
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _row_id: RowId,
        _column_id: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        let list_colors = &cx.theme.colors.list;
        let text_color = if selected { list_colors.text_selected } else { list_colors.text };
        let numeric = matches!(&value, ValueState::Ready(CellValue::Int(_) | CellValue::Float(_)));

        // Keep a supplied run untouched; only None uses local conversion/shaping.
        // Prepared-content and paint-phase obligations remain with the caller.
        if let Some(run) = shaped {
            let text_y = rect.y
                + crate::core::text_engine::compute_control_text_baseline_y(rect.height, run.ascent, run.descent, cx.theme.typography.baseline_offset)
                - run.ascent;
            let x = cx.theme.data_view_value_x(rect, text_padding, run.width, numeric);
            cx.scene.push_text_with_backgrounds(run, x, text_y, text_color, Vec::new(), 3, None);
        } else {
            let text = cell_value_text(&value);
            let font = if numeric { cx.theme.ui_value(font_size) } else { cx.theme.ui_body(font_size) };
            let run = font.shape(cx.text_engine, &text);
            let text_y = rect.y
                + crate::core::text_engine::compute_control_text_baseline_y(rect.height, run.ascent, run.descent, cx.theme.typography.baseline_offset)
                - run.ascent;
            let x = cx.theme.data_view_value_x(rect, text_padding, run.width, numeric);
            cx.scene.push_text_with_backgrounds(&run, x, text_y, text_color, Vec::new(), 3, None);
        }
    }
}
