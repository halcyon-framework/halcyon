//! Shared disclosure-band geometry and passive content.

use super::*;
use crate::core::text_engine::TextEngine;

/// Stock disclosure-header content without a controller or toggle request.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionPreview {
    /// Full caption, subject to the header's ordinary ASCII uppercase display.
    pub label: String,

    /// Externally authored visual expansion value.
    pub expanded: bool,

    /// Use the whole-band inline presentation instead of the default inset control.
    pub inline: bool,

    /// Optional passive marker, independent of focus and expansion.
    pub marker: SectionBandMarker,
}

impl SectionPreview {
    /// Declare the default inset presentation and its expansion value.
    pub fn new(label: impl Into<String>, expanded: bool) -> Self {
        Self {
            label: label.into(),
            expanded,
            inline: false,
            marker: SectionBandMarker::None,
        }
    }
}

pub(crate) struct SectionGeometry {
    pub(super) typography:    SectionSurfaceTypography,
    pub(super) control_width: f32,
    pub(crate) size:          Size,
}

pub(crate) fn measure(theme: &Theme, text: &mut dyn TextEngine, constraints: Constraints, label: &str, inline: bool) -> SectionGeometry {
    let typography = SectionSurfaceTypography::for_theme(theme);
    let run = typography.label.shape(text, &label_text(label));
    let control_width = if inline { theme.geometry.icon.size_small } else { DISCLOSURE_CONTROL_WIDTH };
    let natural_width = H_PADDING * 2.0 + control_width + DISCLOSURE_CONTROL_GAP + run.width;

    SectionGeometry {
        typography,
        control_width,
        size: constrained_size(constraints, natural_width, DISCLOSURE_HEIGHT),
    }
}

pub(crate) fn focus_geometry(rect: RectF, inline: bool) -> FocusIndicatorGeometry {
    if inline {
        FocusIndicatorGeometry { rect, radius: 0.0 }
    } else {
        FocusIndicatorGeometry {
            rect:   disclosure_control_button_rect(disclosure_control_slot_rect(rect)),
            radius: DISCLOSURE_CONTROL_RADIUS,
        }
    }
}

impl SectionGeometry {
    pub(crate) fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        label: &str,
        expanded: bool,
        inline: bool,
        marker: SectionBandMarker,
        hover: f32,
        pressed: f32,
    ) {
        cx.scene.push_rect(rect, cx.theme.colors.list.header_background, LAYER_CONTENT, None);
        paint_band_overlay(cx, rect, hover, pressed);
        paint_hairline(cx, rect);
        paint_marker(cx, rect, marker);

        cx.scene.begin_clip(rect, None);
        if inline {
            let glyph = RectF::new(rect.x + H_PADDING, rect.y, self.control_width, rect.height);
            crate::widgets::disclosure_indicator::paint_disclosure_triangle_with_size(cx, glyph, expanded, self.control_width, LAYER_CONTENT + 2);
        } else {
            paint_disclosure_control(cx, disclosure_control_slot_rect(rect), expanded, hover, pressed);
        }

        let text_rect = RectF::new(
            rect.x + H_PADDING + self.control_width + DISCLOSURE_CONTROL_GAP,
            rect.y,
            (rect.width - H_PADDING * 2.0 - self.control_width - DISCLOSURE_CONTROL_GAP).max(0.0),
            rect.height,
        );
        cx.scene.begin_clip(text_rect, None);
        paint_label_at(cx, text_rect, label, self.typography);
        cx.scene.end_clip();
        cx.scene.end_clip();
    }
}
