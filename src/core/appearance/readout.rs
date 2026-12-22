//! Mutable concrete appearance inputs for HAL350's compact readout family.
//!
//! Public fields remain caller-built raw values. ReadoutAppearance validation
//! checks them without mutation before a widget publishes an instance override;
//! these values do not own activation, selection, theme publication or cadence.

use super::{AppearanceProblem, AppearanceStroke, ButtonPaintCase, InvalidAppearanceValue, nonnegative, positive, valid_color, valid_padding, valid_stroke};
use crate::{
    core::{
        layout::{Alignment, Padding},
        paint::Color,
    },
    platform::font_manager::FontWeight,
};

/// Raw measurement and alignment inputs shared by all paint cases of a readout.
///
/// Default padding is 2 vertically and 5 horizontally per region; font sizes
/// are 12 with Regular label/Medium value weights, no supplied icon sizes,
/// widths or height, and Start alignment. These are raw value defaults, not
/// the theme-specific widget recipes, including the 24-unit/SemiBold split.
/// Validate through [`ReadoutAppearance::validate`] before publication.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutMetrics {
    /// Label insets; default top/bottom 2 and left/right 5 logical units.
    pub label_padding: Padding,

    /// Value insets; default top/bottom 2 and left/right 5 logical units.
    pub value_padding: Padding,

    /// Positive finite label font size accepted by validation; defaults to 12.
    pub label_font_size: f32,

    /// Positive finite value font size accepted by validation; defaults to 12.
    pub value_font_size: f32,

    /// Label shaping weight; defaults to Regular.
    pub label_weight: FontWeight,

    /// Value shaping weight; defaults to Medium, not the split theme's SemiBold.
    pub value_weight: FontWeight,

    /// Optional positive finite label icon size; `None` uses the label font size.
    pub label_icon_size: Option<f32>,

    /// Optional positive finite value icon size; `None` uses the value font size.
    pub value_icon_size: Option<f32>,

    /// Optional finite nonnegative label measurement width. Parent constraints
    /// and the actual allocation can still clip the painted region.
    pub label_width: Option<f32>,

    /// Optional finite nonnegative value measurement width. This affects natural
    /// width; paint uses the allocation remaining after the label, not a separate
    /// guaranteed fixed-width value rectangle.
    pub value_width: Option<f32>,

    /// Optional finite nonnegative natural-height input, still subject to
    /// ordinary parent constraints and allocation. `None` uses owner measurement.
    pub height: Option<f32>,

    /// Horizontal label-content alignment; defaults to Start.
    pub label_alignment: Alignment,

    /// Horizontal value-content alignment; defaults to Start.
    pub value_alignment: Alignment,
}

impl Default for ReadoutMetrics {
    fn default() -> Self {
        Self {
            label_padding:   Padding {
                top:    2.0,
                right:  5.0,
                bottom: 2.0,
                left:   5.0,
            },
            value_padding:   Padding {
                top:    2.0,
                right:  5.0,
                bottom: 2.0,
                left:   5.0,
            },
            label_font_size: 12.0,
            value_font_size: 12.0,
            label_weight:    FontWeight::Regular,
            value_weight:    FontWeight::Medium,
            label_icon_size: None,
            value_icon_size: None,
            label_width:     None,
            value_width:     None,
            height:          None,
            label_alignment: Alignment::Start,
            value_alignment: Alignment::Start,
        }
    }
}

/// Mutable linear-color inputs for one compact readout region.
///
/// Validation requires every stored RGBA component to be finite in inclusive
/// `0..=1`; storage alone does not validate or convert colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutRegionPaint {
    /// Region background fill in linear RGBA.
    pub fill: Color,

    /// Text/icon content ink in linear RGBA, without an implied contrast guarantee.
    pub content: Color,
}

/// Mutable per-state region paint under one shared exterior contour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadoutPaintValues {
    /// Label-region colors, validated even if that region is currently absent.
    pub label: ReadoutRegionPaint,

    /// Value-region colors, validated even if that region is currently absent.
    pub value: ReadoutRegionPaint,

    /// Shared exterior radius; validation requires a finite nonnegative value.
    pub radius: f32,

    /// Optional exterior stroke. `None` omits it; a present stroke needs positive
    /// finite width and valid color, with no fallback stroke synthesized here.
    pub border: Option<AppearanceStroke>,

    /// Optional shared seam, drawn only when both regions exist. `None` omits it;
    /// any supplied stroke is validated even when no seam will be painted.
    pub seam: Option<AppearanceStroke>,
}

/// Caller-built mutable instance appearance, validated before widget publication.
///
/// One metrics set serves all five stored paint cases. Common state precedence
/// is Disabled, Pressed, Hovered, Selected, Resting; focus is separately qualified
/// by the framework. This value does not decide activation, selection, theme
/// changes or frame cadence, and validation adds no contrast or theme fallback.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutAppearance {
    /// Raw shared geometry/typography inputs for every state.
    pub metrics: ReadoutMetrics,

    /// Paint when none of the higher-precedence states applies.
    pub resting: ReadoutPaintValues,

    /// Hover paint, below disabled/pressed and above selected in precedence.
    pub hovered: ReadoutPaintValues,

    /// Paint for the common qualified pressed state while enabled.
    pub pressed: ReadoutPaintValues,

    /// Paint when disabled, taking precedence over the other stored cases.
    pub disabled: ReadoutPaintValues,

    /// Paint for the explicit selected fact when not disabled, pressed or hovered.
    pub selected: ReadoutPaintValues,

    /// Optional separate focus stroke, painted only under the existing qualified
    /// interactive focus-cue owner. `None` omits the cue.
    pub focus: Option<AppearanceStroke>,
}

impl ReadoutAppearance {
    /// Check all stored values without mutation, clamping or normalization.
    ///
    /// Metrics require finite nonnegative padding and finite axis sums, positive
    /// finite font/supplied icon sizes, and finite nonnegative supplied widths
    /// and height. In stored order Resting, Hovered, Pressed, Disabled, Selected,
    /// each case then checks radius, all region RGBA components and optional
    /// border/seam strokes, including unused regions. Focus is checked last.
    ///
    /// # Errors
    ///
    /// Returns [`AppearanceProblem::Invalid`] with the first applicable
    /// [`InvalidAppearanceValue::Metrics`], [`InvalidAppearanceValue::Radius`],
    /// [`InvalidAppearanceValue::ContentColor`], [`InvalidAppearanceValue::Stroke`]
    /// or [`InvalidAppearanceValue::FocusCue`]. Radius is finite/nonnegative;
    /// colors are finite in `0..=1`; strokes have positive finite width and valid
    /// color. Errors carry the category, not a per-field payload. No color-space
    /// conversion, contrast guarantee or fallback is performed.
    pub fn validate(&self) -> Result<(), AppearanceProblem> {
        let fail = |kind| AppearanceProblem::Invalid(kind);
        let m = self.metrics;

        // Reject the shared metrics before visiting any stored paint case.
        if !valid_padding(m.label_padding)
            || !valid_padding(m.value_padding)
            || !positive(m.label_font_size)
            || !positive(m.value_font_size)
            || [m.label_icon_size, m.value_icon_size].into_iter().flatten().any(|v| !positive(v))
            || [m.label_width, m.value_width, m.height].into_iter().flatten().any(|v| !nonnegative(v))
        {
            return Err(fail(InvalidAppearanceValue::Metrics));
        }

        // Every stored case is validated, including states that are not currently painted.
        for p in [self.resting, self.hovered, self.pressed, self.disabled, self.selected] {
            // Exterior geometry must remain finite even for an unused state.
            if !nonnegative(p.radius) {
                return Err(fail(InvalidAppearanceValue::Radius));
            }

            // Check both regions, including one absent from the current widget.
            if [p.label.fill, p.value.fill, p.label.content, p.value.content]
                .into_iter()
                .any(|v| !valid_color(v))
            {
                return Err(fail(InvalidAppearanceValue::ContentColor));
            }

            // Supplied optional strokes remain checked even when they will not be drawn.
            if [p.border, p.seam].into_iter().flatten().any(|s| !valid_stroke(s)) {
                return Err(fail(InvalidAppearanceValue::Stroke));
            }
        }

        // Focus is separately qualified at paint, but its supplied value is always checked.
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
