//! Shared stock Slider track geometry and painting. Input and motion stay in Slider.

use super::*;
use crate::core::theme::{SliderTrackRecipe, Theme};

/// One normalized Slider position without a value domain or an input owner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderPreview {
    /// Finite position in the inclusive interval zero to one.
    pub position: f32,
}

impl SliderPreview {
    /// Declare a position; ControlPreview validates it before installation.
    pub fn new(position: f32) -> Self {
        Self { position }
    }
}

pub(crate) fn body_size(theme: &Theme, style: TrackDisplayStyle) -> Size {
    let geom = &theme.geometry.slider;
    let height = match style {
        TrackDisplayStyle::Track => geom.thumb_diameter,
        TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => theme.geometry.track_bar.bar_height,
        TrackDisplayStyle::Radial => unreachable!("radial Slider owns its separate layout"),
    };

    Size::new(geom.track_length, height.max(theme.geometry.text_field.height))
}

pub(crate) struct TrackLayout {
    pub(crate) layout:       LayoutResult,
    pub(crate) parts:        ResolvedControlParts,
    pub(crate) requirements: ControlPartsRequirements,
    pub(crate) aligned:      bool,
}

pub(crate) fn plain_layout(theme: &Theme, constraints: Constraints, style: TrackDisplayStyle, request: Option<ControlPartsRequest>) -> TrackLayout {
    let natural = body_size(theme, style);
    let requirements = ControlPartsRequirements {
        leading:    Default::default(),
        trailing:   Default::default(),
        body_width: natural.width,
        height:     natural.height,
    };
    let size = constraints.constrain(natural);
    let (columns, aligned) = if let Some(ControlPartsRequest::Arrange(columns)) = request {
        (columns, true)
    } else {
        (
            crate::core::layout::ControlPartColumns::with_trailing_order(
                size.width,
                requirements.leading,
                requirements.trailing,
                crate::core::layout::ControlTrailingOrder::LabelThenValue,
            ),
            false,
        )
    };
    let parts = columns.resolve(requirements, size.height);
    let layout = LayoutResult::new(size, Size::new(columns.content_width().max(size.width), natural.height.max(size.height)));

    TrackLayout {
        layout,
        parts,
        requirements,
        aligned,
    }
}

pub(crate) struct TrackGeometry {
    pub(crate) track:     RectF,
    pub(crate) hit_thumb: RectF,
    pub(crate) thumb:     RectF,
    pub(crate) offset:    f32,
    recipe:               Option<SliderTrackRecipe>,
    accent:               Color,
}

pub(crate) fn track_geometry(theme: &Theme, rect: RectF, body: RectF, aligned: bool, position: f32, scale: f32, one_px: f32) -> TrackGeometry {
    let geom = &theme.geometry.slider;
    let recipe = theme.slider_track_recipe();
    let accent = recipe.map_or_else(|| theme.track_accent_colors(false).0, |recipe| recipe.fill);

    let _track_length = geom.track_length;
    let track_thickness = geom.track_thickness;
    let thumb_diameter = geom.thumb_diameter;

    // Track centered vertically
    let track_y = rect.y + (rect.height - track_thickness) * 0.5;

    // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
    // 1-physical-pixel sunken sculpted border (input control).

    let actual_track_w = body.width;
    let track_x = rect.x + body.x;

    let slot_left = snap_to_physical(track_x, scale);
    let by = snap_to_physical(track_y, scale);
    let slot_right = snap_to_physical(track_x + actual_track_w, scale);
    let bb = snap_to_physical(track_y + track_thickness, scale);
    let thumb_y_logical = rect.y + (rect.height - thumb_diameter) * 0.5;
    let thumb_y_snapped = snap_to_physical(thumb_y_logical, scale);
    let thumb_diameter_snapped = snap_to_physical(rect.y + (rect.height + thumb_diameter) * 0.5, scale) - thumb_y_snapped;
    // Keep the cue outside the visible track, with the thumb touching
    // each visible endpoint. Label/value placement retains the outer slot.
    // SPEC-HAL-012 INV-012-DESKTOP-CONTROLS. The new cue and paint
    // silhouette do not participate in this existing hit/center inset.
    let cue_outset = if theme.ordinary_control_focus() {
        1.0 + 3.0 * one_px
    } else {
        focus_width(theme, one_px, false).max(focus_width(theme, one_px, true)) + 2.0 * one_px
    };
    let inset = if aligned {
        0.0
    } else {
        ((cue_outset / one_px).ceil() * one_px).min(((slot_right - slot_left - thumb_diameter_snapped) * 0.5).max(0.0))
    };
    let bx = slot_left + inset;
    let br = slot_right - inset;
    let bw = br - bx;
    let bh = bb - by;
    let snapped_track = RectF::new(bx, by, bw, bh);

    let thumb_travel = (bw - thumb_diameter_snapped).max(0.0);
    let thumb_x_snapped = snap_to_physical(bx + thumb_travel * position, scale);
    let hit_thumb = RectF::new(thumb_x_snapped, thumb_y_snapped, thumb_diameter_snapped, thumb_diameter_snapped);
    let thumb = if recipe.is_some() { stock_thumb_rect(hit_thumb.center(), rect) } else { hit_thumb };

    TrackGeometry {
        track: snapped_track,
        hit_thumb,
        thumb,
        offset: bx - rect.x,
        recipe,
        accent,
    }
}

pub(crate) fn paint_track(theme: &Theme, cx: &mut PaintContext, geometry: &TrackGeometry, disabled: bool, hover: f32) {
    let track = geometry.track;
    paint_track_well(cx, track, track.height * 0.5, 2);
    let fill_width = geometry.hit_thumb.center().x - track.x;
    if fill_width > 0.0 {
        let fill = RectF::new(track.x, track.y, fill_width, track.height);
        let color = if disabled { theme.colors.borders.default } else { geometry.accent };
        paint_track_extent(cx, fill, track.height * 0.5, color, disabled, 4);
    }
    let color = if disabled { theme.colors.typography.muted } else { geometry.accent };
    if let Some(recipe) = geometry.recipe {
        paint_stock_track_thumb(cx, geometry.thumb, recipe, hover, disabled, 5);
    } else {
        paint_track_thumb(cx, geometry.thumb, color, false, disabled, 5);
    }
}

pub(crate) struct SliderFocus {
    pub(crate) style:         TrackDisplayStyle,
    pub(crate) disabled:      bool,
    pub(crate) value_editing: bool,
    pub(crate) active:        bool,
    pub(crate) captured:      bool,
    pub(crate) focused:       bool,
}

pub(crate) fn focus_width(theme: &Theme, one_px: f32, captured: bool) -> f32 {
    let chrome = theme.control_chrome(
        ControlChromeCategory::TrackRange,
        if captured { ControlChromeState::Captured } else { ControlChromeState::Focused },
        ControlValidationState::Neutral,
    );
    if captured && chrome.focus_width == theme.focus_ring.focused_width {
        chrome.focus_width + one_px
    } else {
        chrome.focus_width
    }
}

pub(crate) fn paint_focus(theme: &Theme, cx: &mut PaintContext, target: RectF, bounds: RectF, state: SliderFocus) {
    let track = state.style == TrackDisplayStyle::Track;
    let captured = track && state.captured;

    if state.disabled || state.value_editing || (!track && state.active) || (!captured && !state.focused) {
        return;
    }

    if track && theme.ordinary_control_focus() {
        if let Some(recipe) = theme.slider_track_recipe() {
            paint_stock_track_indicator_with_capture(cx, target, recipe, state.captured, LAYER_CONTENT + 6);
            return;
        }
    }

    let chrome = theme.control_chrome(
        ControlChromeCategory::TrackRange,
        if captured { ControlChromeState::Captured } else { ControlChromeState::Focused },
        ControlValidationState::Neutral,
    );
    let width = focus_width(theme, cx.one_px(), captured);

    // Keep the Track cue separate from the thumb fill.
    let gap = if track { 2.0 * cx.one_px() } else { 0.0 };
    let outset = width + gap;
    let expanded = target.expand(outset);
    let cue_rect =
        if expanded.left() >= bounds.left() && expanded.right() <= bounds.right() && expanded.top() >= bounds.top() && expanded.bottom() <= bounds.bottom() {
            expanded
        } else {
            let Some(clipped) = expanded.intersection(&bounds) else {
                return;
            };
            clipped
        };
    let radius = match state.style {
        TrackDisplayStyle::Track => target.height * 0.5,
        TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => 0.0,
        TrackDisplayStyle::Radial => chrome.radius,
    };
    let cue_radius = (radius + outset).min(cue_rect.width.min(cue_rect.height) * 0.5);
    cx.scene.push_border_rounded_rect(
        cue_rect,
        if captured { theme.focus_ring.capture_color } else { chrome.focus_color },
        width,
        RoundedCorners::uniform(cue_radius),
        crate::core::paint::LAYER_FOCUS + 1,
        None,
    );
}
