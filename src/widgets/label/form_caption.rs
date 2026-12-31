//! Immutable caption declarations share the ordinary Label measurement owner.

use super::*;
use crate::core::{
    paragraph::TextStyle,
    text_engine::{TextEngine, TextInputError},
};

/// A refused single-line caption or invalid form metric.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormCaptionError {
    /// Captions cannot contain a line break or control character.
    Content,

    /// A size must be positive and finite; a layout extent nonnegative and finite.
    Metric,
}

impl std::fmt::Display for FormCaptionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Content => "form caption must be single-line text",
            Self::Metric => "invalid form caption or row metric",
        })
    }
}

impl std::error::Error for FormCaptionError {}

pub(crate) fn validate(text: &str) -> Result<(), FormCaptionError> {
    if text.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')) {
        Err(FormCaptionError::Content)
    } else {
        Ok(())
    }
}

/// The immutable ordinary Label style shared by a form caption and its reserve.
#[derive(Clone, Debug, PartialEq)]
pub struct FormCaptionStyle {
    size:       Option<f32>,
    typography: Option<TextStyle>,
    role:       LabelColorRole,
}

impl Default for FormCaptionStyle {
    fn default() -> Self {
        Self {
            size:       None,
            typography: None,
            role:       LabelColorRole::Secondary,
        }
    }
}

impl FormCaptionStyle {
    /// Select a finite positive logical size, consuming this style.
    ///
    /// Returns [`FormCaptionError::Metric`] for a nonfinite or nonpositive size.
    pub fn with_size(mut self, size: f32) -> Result<Self, FormCaptionError> {
        if !size.is_finite() || size <= 0.0 {
            return Err(FormCaptionError::Metric);
        }

        self.size = Some(size);
        Ok(self)
    }

    /// Use the same validated typography as an ordinary Label.
    pub fn with_typography(mut self, style: TextStyle) -> Result<Self, TextInputError> {
        style.validate()?;
        self.typography = Some(style);
        Ok(self)
    }

    /// Choose an ordinary Label ink role without changing its measurements.
    pub fn with_color_role(mut self, role: LabelColorRole) -> Self {
        self.role = role;
        self
    }

    pub(crate) fn measure(&self, text: &str, theme: &Theme, engine: &mut dyn TextEngine) -> Size {
        measure(text, theme, engine, self.size, DesktopFont::Regular, true, self.typography.as_ref())
    }

    pub(crate) fn label(&self, text: String) -> Label {
        let mut label = Label::new(text).with_form_caption().with_color_role(self.role);
        label.size = self.size;
        label.typography = self.typography.clone();
        label
    }
}

pub(super) fn font_size(theme: &Theme, size: Option<f32>, form: bool) -> f32 {
    size.unwrap_or_else(|| {
        if form && theme.measured_desktop() && theme.stock_dark_body_size() {
            12.0
        } else {
            theme.typography.font_size
        }
    })
}

pub(super) fn measure(
    text: &str,
    theme: &Theme,
    engine: &mut dyn TextEngine,
    size: Option<f32>,
    face: DesktopFont,
    form: bool,
    style: Option<&TextStyle>,
) -> Size {
    let size_value = style.map_or_else(|| font_size(theme, size, form), |s| s.font_size);
    let font = theme.ui_text(size_value, face);
    let run = font.shape_styled(engine, text, style).expect("UI-TYPOGRAPHY-INPUT: Label measurement failed");

    let metrics = if style.is_some() {
        engine.metrics_styled(style, size_value).expect("UI-TYPOGRAPHY-INPUT: Label metrics failed")
    } else if font.font.is_some() && run.binding.is_some() {
        run.metrics()
    } else {
        engine.metrics(text, size_value)
    };

    // Authored typography bypasses the stock desktop caption height floor.
    let height = if form && theme.measured_desktop() && size.is_none() && style.is_none() {
        metrics.line_height.max(16.0)
    } else {
        metrics.line_height
    };

    Size::new(run.width, height)
}
