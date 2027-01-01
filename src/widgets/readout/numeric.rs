//! Shared inert numeric presentation for prepared cells and scalar readouts.

use crate::{
    core::{
        math::RectF,
        paint::Color,
        text_engine::{GlyphRun, TextEngine, TextMetrics, UiText, compute_control_text_baseline_y},
        widget::PaintContext,
    },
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

impl ValueDirection {
    pub(super) fn prefix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Above => "▲ ",
            Self::Below => "▼ ",
        }
    }
}

// Every piece retains its own real font binding and ordered source-byte address.
pub(crate) struct PreparedNumeric {
    pub marker:      Option<GlyphRun>,
    pub value:       GlyphRun,
    pub value_start: usize,
    pub source_len:  usize,
    pub width:       f32,
    pub metrics:     TextMetrics,
}

impl PreparedNumeric {
    pub(super) fn shape(engine: &mut dyn TextEngine, text: &str, font: UiText, direction: ValueDirection, source_len: usize) -> Self {
        let value_start = direction.prefix().len().min(source_len);
        let marker = (value_start > 0).then(|| font.shape(engine, &text[..value_start]));
        let value = font.shape(engine, &text[value_start..]);
        let metrics = font.run_metrics(engine, &value, None).unwrap_or_else(|_| value.metrics());
        let width = marker.as_ref().map_or(0.0, |run| run.width) + value.width;

        Self {
            marker,
            value,
            value_start,
            source_len,
            width,
            metrics,
        }
    }

    fn pieces(&self) -> impl Iterator<Item = (&GlyphRun, usize, f32, usize)> {
        let marker_width = self.marker.as_ref().map_or(0.0, |run| run.width);

        self.marker.iter().map(|run| (run, 0, 0.0, self.value_start)).chain(std::iter::once((
            &self.value,
            self.value_start,
            marker_width,
            self.source_len.saturating_sub(self.value_start),
        )))
    }

    pub(super) fn hit(&self, x: f32) -> usize {
        if let Some(marker) = &self.marker
            && x < marker.width
        {
            return super::hit_test_run(marker, x).min(self.value_start);
        }

        let marker_width = self.marker.as_ref().map_or(0.0, |run| run.width);

        self.value_start + super::hit_test_run(&self.value, (x - marker_width).max(0.0))
    }

    pub(super) fn paint(&self, cx: &mut PaintContext, x: f32, baseline: f32, ink: Color, selected: Option<(usize, usize)>, layer: u32) {
        for (run, source_start, advance, source_bytes) in self.pieces() {
            let spans = selected
                .map(|(start, end)| {
                    super::selection_spans(
                        run,
                        start.saturating_sub(source_start).min(source_bytes),
                        end.saturating_sub(source_start).min(source_bytes),
                        run.height,
                        0.0,
                        cx.theme.text_selection_color(),
                    )
                })
                .unwrap_or_default();
            cx.text_engine
                .draw_with_backgrounds(run, x + advance, baseline - run.ascent, ink, spans, layer, cx.scene);
        }
    }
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
        DesktopFont::Medium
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
    ) -> (PreparedNumeric, TextMetrics) {
        let font = theme.ui_text(size, self.font_role());
        let run = self.prepare_with_font(engine, font);
        let metrics = run.metrics;
        (run, metrics)
    }

    pub(super) fn prepare_with_font(&self, engine: &mut dyn TextEngine, font: UiText) -> PreparedNumeric {
        PreparedNumeric::shape(engine, &self.caption, font, self.direction, self.caption.len())
    }

    pub(crate) fn paint_prepared(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        selected: bool,
        padding: f32,
        run: &PreparedNumeric,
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
        run.paint(cx, x, baseline, ink, None, if face.is_some() { 4 } else { 3 });
        cx.scene.end_clip();
    }

    /// Draw within the allocated cell and its ancestor clip, using the active palette.
    ///
    /// Invalid or empty geometry emits nothing. Every tone retains the Medium
    /// value face; a directional marker has an independently bound run. Complete
    /// measured readings align to the trailing padding in both palettes.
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
