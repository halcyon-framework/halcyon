//! Stock literal captions and passive leading marks for prepared cell data.

use crate::{
    core::{math::RectF, text_engine::compute_control_text_baseline_y, widget::PaintContext},
    widgets::readout::{PriorityPresentation, StatusMarkerPresentation},
};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// Explicit stock caption ink. It never grants selection or editing authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellCaptionInk {
    /// The table's ordinary primary caption ink.
    #[default]
    Primary,
    /// Subordinate information in the table's secondary ink.
    Secondary,
}

/// Passive leading content with the same renderer as standalone readouts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellCaptionMark {
    /// A separately authored semantic or series marker.
    Status(StatusMarkerPresentation),
    /// A separately authored priority shape and numeral.
    Priority(PriorityPresentation),
    /// A narrow pending strip using the stock focus material.
    Pending,
}

/// Immutable literal caption for a currently admitted Ready cell (HAL-012).
///
/// The caller binds these facts to the current full row/column/value observation.
/// Non-ready or mismatched values must use the ordinary fallback. This presenter
/// owns no provider, subject, state, hit target or interaction.
///
/// ```
/// use halcyon::widgets::{
///     list_view::cell_painter::{CellCaptionMark, CellCaptionPresentation},
///     readout::{Priority, PriorityPresentation},
/// };
/// let caption = CellCaptionPresentation::new("Review")
///     .with_leading(CellCaptionMark::Priority(PriorityPresentation::new(Priority::Advisory)));
/// assert_eq!(caption.text(), "Review");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct CellCaptionPresentation {
    text:    Arc<str>,
    ink:     CellCaptionInk,
    leading: Option<CellCaptionMark>,
}

impl CellCaptionPresentation {
    /// Copy the literal primary caption; absence reserves no mark gutter.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text:    text.into().into(),
            ink:     CellCaptionInk::Primary,
            leading: None,
        }
    }

    /// Set explicit primary or subordinate caption ink.
    pub fn with_ink(mut self, ink: CellCaptionInk) -> Self {
        self.ink = ink;
        self
    }

    /// Add one stock passive leading mark, without a new hit region.
    pub fn with_leading(mut self, mark: CellCaptionMark) -> Self {
        self.leading = Some(mark);
        self
    }

    /// The exact caller-supplied caption.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Draw using the actual allocation, current palette and ordinary row-state ink.
    pub fn paint(&self, cx: &mut PaintContext, rect: RectF, selected: bool, size: f32, padding: f32) {
        if rect.width <= 0.0
            || rect.height <= 0.0
            || size <= 0.0
            || ![rect.x, rect.y, rect.right(), rect.bottom(), size, padding].into_iter().all(f32::is_finite)
        {
            return;
        }

        let inset = padding.max(0.0).min(rect.width * 0.5);
        let mut text_rect = RectF::new(rect.x + inset, rect.y, (rect.width - 2.0 * inset).max(0.0), rect.height);
        cx.scene.begin_clip(rect, None);
        if let Some(mark) = self.leading {
            if mark == CellCaptionMark::Pending {
                let area = RectF::new(
                    rect.x + 1.0_f32.min(rect.width),
                    rect.y + 2.0_f32.min(rect.height),
                    3.0_f32.min((rect.width - 1.0).max(0.0)),
                    (rect.height - 4.0).max(0.0),
                );
                if area.width > 0.0 && area.height > 0.0 {
                    cx.scene.push_rect(area, cx.theme.colors.borders.focus, 3, None);
                    let start = text_rect.x.max(area.right() + 1.0).min(text_rect.right());
                    text_rect.width = text_rect.right() - start;
                    text_rect.x = start;
                }
            } else {
                let extent = match mark {
                    CellCaptionMark::Status(mark) => mark.extent(),
                    CellCaptionMark::Priority(_) => 16.0,
                    CellCaptionMark::Pending => unreachable!(),
                }
                .min(text_rect.width)
                .min(rect.height);
                let area = RectF::new(text_rect.x, rect.center().y - extent / 2.0, extent, extent);
                match mark {
                    CellCaptionMark::Status(mark) => mark.paint(cx, area, 3),
                    CellCaptionMark::Priority(mark) => mark.paint(cx, area, 3),
                    CellCaptionMark::Pending => unreachable!(),
                }
                let leading = (extent + 6.0).min(text_rect.width);
                text_rect.x += leading;
                text_rect.width -= leading;
            }
        }

        if text_rect.width <= 0.0 || text_rect.height <= 0.0 {
            cx.scene.end_clip();
            return;
        }

        let ink = if selected {
            cx.theme.colors.list.text_selected
        } else if self.ink == CellCaptionInk::Secondary {
            cx.theme.colors.typography.secondary
        } else {
            cx.theme.colors.list.text
        };
        let font = cx.theme.ui_body(size);
        let run = font.shape(cx.text_engine, &self.text);
        let metrics = font.run_metrics(cx.text_engine, &run, None).unwrap_or_else(|_| run.metrics());
        let baseline = text_rect.y + compute_control_text_baseline_y(text_rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        cx.scene.begin_clip(text_rect, None);
        cx.scene
            .push_text_with_backgrounds(&run, text_rect.x, baseline - run.ascent, ink, Vec::new(), 3, None);
        cx.scene.end_clip();
        cx.scene.end_clip();
    }
}
