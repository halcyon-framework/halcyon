//! Semantic display materials. These roles confer no input or domain authority.

use super::{Color, Theme};

/// A theme-relative foreground for an ordinary Label, independent of validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackTextRole {
    /// Supporting information.
    Secondary,
    /// Critical or rejected information.
    Error,
    /// A warning accompanying a readable explanation.
    Warning,
    /// Accepted or healthy information.
    Success,
    /// Pending input; uses focus ink without establishing focus.
    Pending,
    /// Contrasting information on an explicitly solid critical alarm.
    OnCritical,
}

/// Stock material for an in-flow Flex message band, separate from its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBandStyle {
    /// Neutral informational material.
    Notice,
    /// Tinted warning material.
    Warning,
    /// Tinted critical material.
    Critical,
    /// Explicit solid critical material.
    SolidCritical,
}

impl MessageBandStyle {
    /// The matching Label foreground; nested controls keep their own materials.
    pub fn foreground(self) -> FeedbackTextRole {
        match self {
            Self::Notice => FeedbackTextRole::Secondary,
            Self::Warning => FeedbackTextRole::Warning,
            Self::Critical => FeedbackTextRole::Error,
            Self::SolidCritical => FeedbackTextRole::OnCritical,
        }
    }
}

impl Theme {
    /// Resolve a passive feedback foreground against this current theme.
    pub fn feedback_ink(&self, role: FeedbackTextRole) -> Color {
        match role {
            FeedbackTextRole::Secondary => self.colors.typography.secondary,
            FeedbackTextRole::Error => self.desktop_error_ink(),
            FeedbackTextRole::Warning => self.desktop_warning_ink(),
            FeedbackTextRole::Success => {
                if self.colors.semantic.success == self.stock_material_colors().semantic.success {
                    if self.is_dark() {
                        Color::from_hex(0x7cc48f)
                    } else {
                        super::graphite::light(super::graphite::HEALTHY)
                    }
                } else {
                    self.colors.semantic.success
                }
            }
            FeedbackTextRole::Pending => self.colors.borders.focus,
            FeedbackTextRole::OnCritical => crate::core::appearance::contrasted_color(Color::WHITE, self.colors.semantic.error, self.is_dark()),
        }
    }

    pub(crate) fn message_band_material(&self, style: MessageBandStyle) -> (Color, Option<Color>) {
        match style {
            MessageBandStyle::Notice => (self.colors.surfaces.level2, Some(self.colors.borders.default)),
            MessageBandStyle::Warning => {
                let warning = self.colors.semantic.warning;
                let fill = if warning == self.stock_material_colors().semantic.warning {
                    Color::from_hex(if self.is_dark() { 0x45381c } else { 0xf5e7bf })
                } else {
                    self.colors.surfaces.level1.lerp(warning, 0.16)
                };
                (fill, Some(warning))
            }
            MessageBandStyle::Critical => (self.colors.semantic.error.with_alpha(0.16), Some(self.colors.semantic.error)),
            MessageBandStyle::SolidCritical => (self.colors.semantic.error, None),
        }
    }
}
