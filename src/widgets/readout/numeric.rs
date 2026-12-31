//! Shared inert numeric presentation for prepared cells and scalar readouts.

use crate::{
    core::{math::RectF, paint::Color, text_engine::compute_control_text_baseline_y, widget::PaintContext},
    platform::font_manager::DesktopFont,
};
use std::sync::Arc;

/// An application-supplied direction; the presenter does not infer a limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueDirection {
    /// No directional mark.
    #[default]
    None,

    /// An upward triangle before the reading.
    Above,

    /// A downward triangle before the reading.
    Below,
}

/// Stock value material, independent of selection and alarm policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueTone {
    /// Ordinary text without a semantic face.
    #[default]
    Neutral,

    /// Solid warning face with contrasting dark text.
    Warning,

    /// Solid error face with contrasting light text.
    Error,
}

/// An immutable, preformatted value drawn through the stock table readout path.
///
/// The application owns formatting, direction and tone. This presentation owns
/// right alignment, typography, clipping and stock palette materials. It reads no
/// provider and has no interaction or scheduling authority. Semantic faces take
/// precedence over row selection. Use the same presenter for ordinary values.
///
/// ```
/// use halcyon::{
///     core::{math::RectF, widget::PaintContext},
///     widgets::list_view::cell_painter::{ValueDirection, ValuePresentation, ValueTone},
/// };
///
/// fn draw_reading(cx: &mut PaintContext, allocation: RectF) {
///     let reading = ValuePresentation::new("18.7", ValueDirection::Below, ValueTone::Warning);
///     reading.paint(cx, allocation, false, 13.0, 6.0);
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValuePresentation {
    text:      Arc<str>,
    caption:   Arc<str>,
    direction: ValueDirection,
    tone:      ValueTone,
    subdued:   bool,
}

impl ValuePresentation {
    /// Copy the exact display text and the separately authored directional cue.
    pub fn new(text: impl Into<String>, direction: ValueDirection, tone: ValueTone) -> Self {
        let text: Arc<str> = text.into().into();
        let caption = Self::caption(&text, direction);

        Self {
            text,
            caption,
            direction,
            tone,
            subdued: false,
        }
    }

    /// Use the secondary text role for an ordinary unavailable readout.
    pub fn with_subdued(mut self, subdued: bool) -> Self {
        self.subdued = subdued;
        self
    }

    /// The caller's exact display string, without the directional mark.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The separately authored directional cue.
    pub fn direction(&self) -> ValueDirection {
        self.direction
    }

    /// The stock semantic material.
    pub fn tone(&self) -> ValueTone {
        self.tone
    }

    pub(crate) fn set_text(&mut self, text: String) -> bool {
        if self.text() == text {
            return false;
        }
        self.text = text.into();
        self.prepare_caption();
        true
    }

    pub(crate) fn set_direction(&mut self, direction: ValueDirection) -> bool {
        if self.direction == direction {
            return false;
        }
        self.direction = direction;
        self.prepare_caption();
        true
    }

    pub(crate) fn set_tone(&mut self, tone: ValueTone) -> bool {
        if self.tone == tone {
            return false;
        }
        self.tone = tone;
        true
    }

    fn prepare_caption(&mut self) {
        self.caption = Self::caption(&self.text, self.direction);
    }

    fn caption(text: &Arc<str>, direction: ValueDirection) -> Arc<str> {
        match direction {
            ValueDirection::None => text.clone(),
            ValueDirection::Above => format!("▲ {text}").into(),
            ValueDirection::Below => format!("▼ {text}").into(),
        }
    }

    pub(crate) fn display_text(&self) -> &str {
        &self.caption
    }

    pub(crate) fn font_role(&self) -> DesktopFont {
        if self.tone == ValueTone::Neutral { DesktopFont::Medium } else { DesktopFont::SemiBold }
    }

    pub(crate) fn colors(&self, theme: &crate::core::theme::Theme, selected: bool) -> (Option<Color>, Color) {
        match self.tone {
            ValueTone::Warning => (Some(theme.colors.semantic.warning), Color::BLACK),
            ValueTone::Error => (Some(theme.colors.semantic.error), Color::WHITE),
            ValueTone::Neutral => (
                None,
                if self.subdued {
                    theme.colors.typography.secondary
                } else if selected {
                    theme.colors.list.text_selected
                } else {
                    theme.colors.list.text
                },
            ),
        }
    }

    pub(crate) fn prepare(
        &self,
        theme: &crate::core::theme::Theme,
        engine: &mut dyn crate::core::text_engine::TextEngine,
        size: f32,
    ) -> (crate::core::text_engine::GlyphRun, crate::core::text_engine::TextMetrics) {
        let font = theme.ui_text(size, self.font_role());
        let run = font.shape(engine, &self.caption);
        let metrics = font.run_metrics(engine, &run, None).unwrap_or_else(|_| run.metrics());
        (run, metrics)
    }

    pub(crate) fn paint_prepared(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        selected: bool,
        padding: f32,
        run: &crate::core::text_engine::GlyphRun,
        baseline: f32,
        ordinary_ink: Option<Color>,
    ) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let (face, ink) = self.colors(cx.theme, selected);
        let ink = if self.tone == ValueTone::Neutral && !self.subdued { ordinary_ink.unwrap_or(ink) } else { ink };
        let x = rect.right() - padding.max(0.0).min(rect.width) - run.width;
        cx.scene.begin_clip(rect, None);
        if let Some(face) = face {
            cx.scene.push_rect(rect, face, 3, None);
        }
        cx.scene
            .push_text_with_backgrounds(run, x, baseline - run.ascent, ink, Vec::new(), if face.is_some() { 4 } else { 3 }, None);
        cx.scene.end_clip();
    }

    /// Draw within the allocated cell and its ancestor clip, using the active palette.
    ///
    /// Invalid or empty geometry emits nothing. Normal text uses Medium, semantic
    /// text SemiBold. All values align to the trailing padding in both palettes.
    pub fn paint(&self, cx: &mut PaintContext, rect: RectF, selected: bool, font_size: f32, padding: f32) {
        if rect.width <= 0.0
            || rect.height <= 0.0
            || ![rect.x, rect.y, rect.right(), rect.bottom(), font_size, padding]
                .into_iter()
                .all(f32::is_finite)
            || font_size <= 0.0
        {
            return;
        }

        let (run, metrics) = self.prepare(cx.theme, cx.text_engine, font_size);
        let baseline = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
        self.paint_prepared(cx, rect, selected, padding, &run, baseline, None);
    }
}
