//! HAL350 §6: concrete, validated configuration for the compact readout family.
use super::{
    AppearanceProblem, AppearanceStroke, ButtonPaintCase, InvalidAppearanceValue, nonnegative,
    positive, valid_color, valid_padding, valid_stroke,
};
use crate::core::{
    layout::{Alignment, Padding},
    paint::Color,
};
use crate::platform::font_manager::FontWeight;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutMetrics {
    pub label_padding: Padding,
    pub value_padding: Padding,
    pub label_font_size: f32,
    pub value_font_size: f32,
    pub label_weight: FontWeight,
    pub value_weight: FontWeight,
    pub label_icon_size: Option<f32>,
    pub value_icon_size: Option<f32>,
    pub label_width: Option<f32>,
    pub value_width: Option<f32>,
    pub height: Option<f32>,
    pub label_alignment: Alignment,
    pub value_alignment: Alignment,
}

impl Default for ReadoutMetrics {
    fn default() -> Self {
        Self {
            label_padding: Padding {
                top: 2.0,
                right: 5.0,
                bottom: 2.0,
                left: 5.0,
            },
            value_padding: Padding {
                top: 2.0,
                right: 5.0,
                bottom: 2.0,
                left: 5.0,
            },
            label_font_size: 12.0,
            value_font_size: 12.0,
            label_weight: FontWeight::Regular,
            value_weight: FontWeight::Medium,
            label_icon_size: None,
            value_icon_size: None,
            label_width: None,
            value_width: None,
            height: None,
            label_alignment: Alignment::Start,
            value_alignment: Alignment::Start,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutRegionPaint {
    pub fill: Color,
    pub content: Color,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutPaintValues {
    pub label: ReadoutRegionPaint,
    pub value: ReadoutRegionPaint,
    pub radius: f32,
    pub border: Option<AppearanceStroke>,
    pub seam: Option<AppearanceStroke>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutAppearance {
    pub metrics: ReadoutMetrics,
    pub resting: ReadoutPaintValues,
    pub hovered: ReadoutPaintValues,
    pub pressed: ReadoutPaintValues,
    pub disabled: ReadoutPaintValues,
    pub selected: ReadoutPaintValues,
    pub focus: Option<AppearanceStroke>,
}

impl ReadoutAppearance {
    pub fn validate(&self) -> Result<(), AppearanceProblem> {
        let fail = |kind| AppearanceProblem::Invalid(kind);
        let m = self.metrics;
        if !valid_padding(m.label_padding)
            || !valid_padding(m.value_padding)
            || !positive(m.label_font_size)
            || !positive(m.value_font_size)
            || [m.label_icon_size, m.value_icon_size]
                .into_iter()
                .flatten()
                .any(|v| !positive(v))
            || [m.label_width, m.value_width, m.height]
                .into_iter()
                .flatten()
                .any(|v| !nonnegative(v))
        {
            return Err(fail(InvalidAppearanceValue::Metrics));
        }
        for p in [
            self.resting,
            self.hovered,
            self.pressed,
            self.disabled,
            self.selected,
        ] {
            if !nonnegative(p.radius) {
                return Err(fail(InvalidAppearanceValue::Radius));
            }
            if [p.label.fill, p.value.fill, p.label.content, p.value.content]
                .into_iter()
                .any(|v| !valid_color(v))
            {
                return Err(fail(InvalidAppearanceValue::ContentColor));
            }
            if [p.border, p.seam]
                .into_iter()
                .flatten()
                .any(|s| !valid_stroke(s))
            {
                return Err(fail(InvalidAppearanceValue::Stroke));
            }
        }
        if self.focus.is_some_and(|s| !valid_stroke(s)) {
            return Err(fail(InvalidAppearanceValue::FocusCue));
        }
        Ok(())
    }

    pub(crate) fn paint(&self, case: ButtonPaintCase) -> ReadoutPaintValues {
        match case {
            ButtonPaintCase::Resting => self.resting,
            ButtonPaintCase::Hovered => self.hovered,
            ButtonPaintCase::Pressed => self.pressed,
            ButtonPaintCase::Disabled => self.disabled,
            ButtonPaintCase::Selected => self.selected,
        }
    }
}
