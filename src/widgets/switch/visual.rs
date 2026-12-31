//! Shared Switch geometry and visual operations.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

pub(crate) struct SwitchVisual<'a> {
    pub(crate) label:      Option<&'a str>,
    pub(crate) label_side: LabelSide,
    pub(crate) on:         bool,
    pub(crate) disabled:   bool,
    pub(crate) hover_t:    f32,
    pub(crate) toggle_t:   f32,
    pub(crate) appearance: Option<SwitchAppearance>,
    pub(crate) focus_cue:  bool,
    pub(crate) captured:   bool,
}

pub(crate) fn measure(theme: &Theme, text: &mut dyn TextEngine, label: Option<&str>, constraints: Constraints) -> (Size, f32) {
    let geom = &theme.geometry.switch;
    let content_width = label.map_or(geom.track_width, |label| {
        let (width, _) = theme.ui_body(theme.typography.font_size).measure(text, label);
        geom.track_width + geom.label_gap + width
    });
    let height = theme.geometry.text_field.height.clamp(constraints.min_height, constraints.max_height);

    (Size::new(content_width.min(constraints.max_width), height), content_width)
}

impl SwitchVisual<'_> {
    fn paint_rounded_indicator(&self, theme: &Theme, cx: &mut PaintContext, track: RectF, appearance: SwitchAppearance) {
        let extent = track.width.min(track.height);

        if extent <= 0.0
            || ![track.x, track.y, track.width, track.height, track.right(), track.bottom()]
                .into_iter()
                .all(f32::is_finite)
        {
            return;
        }

        let (track_color, thumb_color) = if self.on {
            (appearance.on_track(), appearance.on_thumb())
        } else {
            (appearance.off_track(), appearance.off_thumb())
        };

        let (track_color, thumb_color) = if self.disabled {
            (
                track_color.lerp(theme.colors.surfaces.content, 0.5).with_alpha(track_color.a),
                thumb_color.lerp(theme.colors.typography.muted, 0.5).with_alpha(thumb_color.a),
            )
        } else {
            let lift = 0.08 * self.hover_t.clamp(0.0, 1.0);
            (track_color.lighten(lift), thumb_color.lighten(lift))
        };

        cx.scene
            .push_rounded_rect(track, track_color, RoundedCorners::uniform(extent * 0.5), LAYER_CONTENT, cx.scene_key);

        if let Some(thumb) = self.rounded_thumb(theme, cx, track) {
            cx.scene
                .push_rounded_rect(thumb, thumb_color, RoundedCorners::uniform(thumb.height * 0.5), LAYER_CONTENT + 2, cx.scene_key);
        }
    }
    fn rounded_thumb(&self, theme: &Theme, cx: &PaintContext, track: RectF) -> Option<RectF> {
        let extent = track.width.min(track.height);
        let geometry = &theme.geometry.switch;
        let scale = cx.scale_factor;
        let inset = snap_to_physical(geometry.thumb_inset, scale);
        let diameter = snap_to_physical(geometry.thumb_diameter, scale);

        if !inset.is_finite() || !diameter.is_finite() {
            return None;
        }

        let inset = inset.clamp(0.0, extent * 0.5);
        let diameter = diameter.min(extent - 2.0 * inset);

        if diameter <= 0.0 {
            return None;
        }

        let left = track.x + inset;
        let travel = (track.width - 2.0 * inset - diameter).max(0.0);
        let x = snap_to_physical(left + travel * self.toggle_t.clamp(0.0, 1.0), scale).clamp(left, left + travel);

        x.is_finite()
            .then(|| RectF::new(x, track.y + (track.height - diameter) * 0.5, diameter, diameter))
    }
    fn paint_stock_indicator(&self, theme: &Theme, cx: &mut PaintContext, track: RectF, recipe: SliderTrackRecipe) {
        let extent = track.width.min(track.height);
        if extent <= 0.0 || !extent.is_finite() {
            return;
        }
        let radius = 2.0_f32.min(extent * 0.5);
        let corners = RoundedCorners::uniform(radius);
        let pixel = theme.geometry.switch.border_thickness;
        let (edge, face) = theme.switch_track_recipe(self.on, self.hover_t.clamp(0.0, 1.0), self.disabled);
        cx.scene.push_rounded_rect(track, edge, corners, LAYER_CONTENT, cx.scene_key);
        if extent > 2.0 * pixel {
            cx.scene.push_gradient_rect(
                RectF::new(track.x + pixel, track.y + pixel, track.width - 2.0 * pixel, track.height - 2.0 * pixel),
                radius - pixel,
                &face,
                LAYER_CONTENT + 1,
                None,
            );
        }
        if let Some(thumb) = self.rounded_thumb(theme, cx, track) {
            let fill = if self.disabled {
                theme.disabled_control_ink()
            } else if self.on {
                theme.desktop_selector_mark()
            } else {
                recipe.thumb
            };
            cx.scene.push_rect(thumb, fill, LAYER_CONTENT + 3, None);
        }
        if !self.disabled && self.focus_cue && !self.captured && theme.ordinary_control_focus() {
            cx.paint_control_focus(track, radius, f32::INFINITY, false, LAYER_CONTENT + 5);
        }
    }
    pub(crate) fn paint(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF) {
        let geom = &theme.geometry.switch;

        let track_width = geom.track_width;
        let track_height = geom.track_height;

        // SPEC-HAL-208A INV-H1/H4: shape the owned label once; its width sets the
        // leading offset. Trailing (default) keeps the track at rect.x, so the
        // reported width stays side-symmetric and layout is unchanged. label_x is
        // meaningful only when a label exists.
        let label_font_size = theme.typography.font_size;
        let font = theme.ui_body(label_font_size);
        let label_run = self.label.as_ref().map(|t| font.shape(cx.text_engine, t));
        let (track_x, label_x) = match (&label_run, self.label_side) {
            (Some(run), LabelSide::Leading) => (rect.x + run.width + geom.label_gap, rect.x),
            (Some(_), LabelSide::Trailing) => (rect.x, rect.x + track_width + geom.label_gap),
            (None, _) => (rect.x, rect.x),
        };

        // Track centered vertically in rect
        let track_y = rect.y + (rect.height - track_height) * 0.5;

        let scale = cx.scale_factor;
        let bx = snap_to_physical(track_x, scale);
        let by = snap_to_physical(track_y, scale);
        let br = snap_to_physical(track_x + track_width, scale);
        let bb = snap_to_physical(track_y + track_height, scale);
        let bw = (br - bx).max(0.0);
        let bh = (bb - by).max(0.0);
        let snapped_track = RectF::new(bx, by, bw, bh);

        if let Some(appearance) = self.appearance {
            self.paint_rounded_indicator(theme, cx, snapped_track, appearance);
        } else if let Some(recipe) = theme.slider_track_recipe().filter(|_| theme.ordinary_switch()) {
            self.paint_stock_indicator(theme, cx, snapped_track, recipe);
        } else {
            let hover_t = if self.disabled { 0.0 } else { self.hover_t };

            // Track colors. Hover lifts the recessed track without changing the
            // binary state signal, which stays on the thumb.
            let track_bg = theme.colors.surfaces.content.lerp(theme.colors.surfaces.level2, hover_t);

            let one_px = cx.one_px();

            if bw > 0.0 && bh > 0.0 {
                cx.scene.push_rect(snapped_track, track_bg, LAYER_CONTENT, cx.scene_key);

                let shadow = theme.colors.borders.shadow;
                let highlight = theme.colors.borders.highlight;
                cx.scene.push_rect(RectF::new(bx, by, bw, one_px), shadow, LAYER_CONTENT + 1, None);
                cx.scene
                    .push_rect(RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px), shadow, LAYER_CONTENT + 1, None);
                cx.scene.push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, LAYER_CONTENT + 1, None);
                cx.scene
                    .push_rect(RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px), highlight, LAYER_CONTENT + 1, None);
            }

            // The filled half-track slides without changing owner bounds.
            let t = self.toggle_t;
            let thumb_width = track_width / 2.0;
            let thumb_height = track_height;
            let thumb_travel = track_width - thumb_width;
            let thumb_x_logical = track_x + thumb_travel * t;
            let thumb_y_logical = track_y;
            let thumb_x_snapped = snap_to_physical(thumb_x_logical, scale);
            let thumb_y_snapped = snap_to_physical(thumb_y_logical, scale);
            let thumb_w_snapped = snap_to_physical(thumb_x_logical + thumb_width, scale) - thumb_x_snapped;
            let thumb_h_snapped = snap_to_physical(thumb_y_logical + thumb_height, scale) - thumb_y_snapped;
            let thumb_rect = RectF::new(thumb_x_snapped, thumb_y_snapped, thumb_w_snapped, thumb_h_snapped);

            let thumb_color = if self.disabled {
                theme.colors.typography.muted
            } else if self.on {
                theme.colors.accents.primary.lerp(theme.colors.accents.hover, hover_t)
            } else {
                theme.colors.borders.strong.lerp(theme.colors.controls.border_hover, hover_t)
            };

            if thumb_w_snapped > 0.0 && thumb_h_snapped > 0.0 {
                cx.scene.push_rect(thumb_rect, thumb_color, LAYER_CONTENT + 2, cx.scene_key);
            }
        }

        // SPEC-HAL-208/208A INV-C1/H4: paint label after track (paint order is
        // side-independent). Position (label_x) is computed above per side.
        if let Some(run) = &label_run {
            // SPEC-HAL-092/208: Baseline-aligned label text
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("switch caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
            let label_y = baseline_y - metrics.ascent;

            let text_color = if self.appearance.is_some() && !self.disabled {
                theme.colors.typography.primary
            } else {
                theme.field_caption_color(self.disabled)
            };
            cx.text_engine.draw(run, label_x, label_y, text_color, LAYER_CONTENT + 3, cx.scene);
        }
    }
}
