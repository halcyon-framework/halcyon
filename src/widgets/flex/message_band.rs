//! Stock message materials on the existing passive Flex and ordinary children.

use super::*;

#[cfg(test)]
mod tests;

impl Flex {
    /// Author a stock in-flow band. Children remain ordinary mounted widgets.
    /// The six-pixel vertical padding leaves room for a 26px Button in 32px.
    /// A literal background remains controlling.
    ///
    /// ```
    /// use halcyon::{core::{composition::{flex, widget}, layout::FlexParams},
    ///     widgets::{flex::{Flex, MessageBandStyle}, label::Label, button::Button}};
    /// let body = flex(Flex::row().with_message_band(MessageBandStyle::Warning), (
    ///     widget(Label::new("A reading requires review")
    ///         .with_feedback_ink(MessageBandStyle::Warning.foreground()))
    ///         .with_flex(FlexParams::new(1.0, 1.0, 1.0)),
    ///     widget(Button::with_text("Review")).with_flex(FlexParams::new(0.0, 0.0, 0.0)),
    /// ));
    /// ```
    pub fn with_message_band(mut self, style: MessageBandStyle) -> Self {
        self.set_message_band(style);
        self.band_layout_dirty = false;
        self.band_paint_dirty = false;
        self
    }

    /// Replace the role; an equal echo is inert and a role change needs paint.
    /// First enrollment additionally installs stock band metrics and needs Layout.
    pub fn set_message_band(&mut self, style: MessageBandStyle) -> bool {
        if self.message_band() == Some(style) {
            return false;
        }
        if self.message_band().is_none() {
            self.padding = EdgeInsets {
                left:   11.0,
                right:  8.0,
                top:    3.0,
                bottom: 3.0,
            };
            self.spacing = 8.0;
            self.align_items = Alignment::Center;
            self.band_layout_dirty = true;
        }
        self.treatment = Some(FlexTreatment::Message(style));
        self.band_paint_dirty = true;
        true
    }

    /// The explicit material, without inferring severity from any child.
    pub fn message_band(&self) -> Option<MessageBandStyle> {
        match self.treatment {
            Some(FlexTreatment::Message(style)) => Some(style),
            _ => None,
        }
    }

    pub(super) fn paint_message_band(&self, cx: &mut PaintContext, rect: RectF, style: MessageBandStyle) {
        if rect.width <= 0.0 || rect.height <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }
        let (fill, edge) = cx.theme.message_band_material(style);
        // Grid/pane backgrounds are at zero. The band is below child content;
        // its edge is disjoint from the stock eleven-pixel child inset.
        cx.scene.push_rect(rect, self.background.unwrap_or(fill), 1, cx.scene_key);
        if let Some(edge) = edge {
            cx.scene.push_rect(RectF::new(rect.x, rect.y, rect.width.min(3.0), rect.height), edge, 2, None);
        }
    }
}
