//! Shared Checkbox measurement and presentation; no interaction or animation owner.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum CheckMark {
    Empty,
    Checked,
    Partial,
}

pub(crate) struct CheckboxVisual<'a> {
    pub(crate) label:        Option<&'a str>,
    pub(crate) checked:      bool,
    pub(crate) disabled:     bool,
    pub(crate) check_t:      f32,
    pub(crate) hover_t:      f32,
    pub(crate) press:        f32,
    pub(crate) focus_cue:    bool,
    pub(crate) captured:     bool,
    pub(crate) integrated:   bool,
    pub(crate) full_surface: bool,
}

pub(crate) fn measure(theme: &Theme, text: &mut dyn TextEngine, label: Option<&str>, constraints: Constraints) -> (Size, f32) {
    let geom = &theme.geometry.checkbox;
    let content_width = label.map_or(geom.size, |label| {
        let (width, _) = theme.ui_body(theme.typography.font_size).measure(text, label);
        geom.size + geom.label_gap + width
    });
    let width = if label.is_some() || !constraints.max_width.is_finite() {
        content_width.min(constraints.max_width)
    } else {
        constraints.max_width
    };
    let height = theme.geometry.text_field.height.clamp(constraints.min_height, constraints.max_height);

    (Size::new(width, height), content_width)
}

impl CheckboxVisual<'_> {
    pub(crate) fn paint(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF) {
        self.paint_mark(theme, cx, rect, CheckMark::Checked);
    }

    pub(super) fn paint_mark(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF, mark: CheckMark) {
        let geom = &theme.geometry.checkbox;

        let integrated = self.integrated;
        let full_surface = integrated && self.full_surface;

        if integrated {
            cx.scene.begin_clip(rect, None);
        }

        // Checkbox box is square, centered vertically in rect.
        // SPEC-HAL-093 v3: derived rect — snap so the 1px border is consistent.
        let box_size = geom.size;
        let box_y = rect.y + (rect.height - box_size) / 2.0;
        let box_x = if integrated { rect.x + (rect.width - box_size) * 0.5 } else { rect.x };
        let box_rect = RectF::new(box_x, box_y, box_size, box_size);

        let check_t = self.check_t;
        let hover_t = if self.disabled { 0.0 } else { self.hover_t };

        // Colors: lerp surface→accent via check_t for smooth check transition.
        let bg_color = if self.disabled {
            if self.checked { theme.colors.borders.default } else { theme.colors.surfaces.content }
        } else {
            let unchecked_fill = theme.colors.surfaces.content.lerp(theme.colors.surfaces.level2, hover_t);
            let checked_fill = if full_surface {
                theme.colors.accents.background.lerp(theme.colors.accents.hover, 0.10 * hover_t)
            } else {
                theme.colors.accents.primary.lerp(theme.colors.accents.hover, hover_t)
            };
            unchecked_fill.lerp(checked_fill, check_t)
        };

        // Visible 1px border so the checkbox box reads against any container
        // surface (page, GroupBox, or elevated Card background). Hover shifts
        // the edge toward the control hover token without using a focus ring.
        let border_color = if self.disabled {
            theme.colors.borders.default
        } else {
            theme.colors.borders.default.lerp(theme.colors.controls.border_hover, hover_t)
        };

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel border thickness regardless of DPI.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = snap_to_physical(box_rect.x, scale);
        let by = snap_to_physical(box_rect.y, scale);
        let br = snap_to_physical(box_rect.right(), scale);
        let bb = snap_to_physical(box_rect.bottom(), scale);
        let bw = br - bx;
        let bh = bb - by;
        let snapped_box = RectF::new(bx, by, bw, bh);

        let surface = if full_surface {
            let x = crate::core::math::snap_to_physical(rect.x, scale);
            let y = crate::core::math::snap_to_physical(rect.y, scale);
            RectF::new(
                x,
                y,
                (crate::core::math::snap_to_physical(rect.right(), scale) - x).max(0.0),
                (crate::core::math::snap_to_physical(rect.bottom(), scale) - y).max(0.0),
            )
        } else {
            snapped_box
        };
        let press_val = self.press;
        let mut composed_fill = bg_color;
        let mechanical = !full_surface && theme.ordinary_checkbox();
        let glyph_layer = if mechanical { LAYER_CONTENT + 5 } else { LAYER_CONTENT + 2 };

        if mechanical {
            let radius = geom.radius.min(bw.min(bh).max(0.0) * 0.5);
            let recipe = theme.checkbox_recipe(check_t, hover_t, press_val, self.disabled);
            if let Some((offset, blur, color)) = theme.control_contact_shadow().filter(|_| !integrated) {
                cx.paint_drop_shadow_spread(surface, radius, offset, 0.0, blur, color, LAYER_CONTENT);
            }

            paint_binary_indicator_with_theme(theme, cx, surface, radius, &recipe, LAYER_CONTENT + 1);

            if !integrated && !self.disabled && self.focus_cue && !self.captured && theme.ordinary_control_focus() {
                let clearance = geom.checkmark_inset - geom.checkmark_thickness * 0.5;
                cx.paint_control_focus(surface, radius, clearance, false, glyph_layer - 1);
            }
        } else {
            cx.scene.push_rect(surface, bg_color, 2, cx.scene_key);
            if !full_surface {
                for edge in [
                    RectF::new(bx, by, bw, one_px),
                    RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px),
                    RectF::new(bx, bb - one_px, bw, one_px),
                    RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px),
                ] {
                    cx.scene.push_rect(edge, border_color, 3, None);
                }
            }
            if press_val > 0.001 {
                let alpha = press_val * press_val * 0.15;
                let overlay_color = Color::from_srgb(0.0, 0.0, 0.0, alpha);
                composed_fill = bg_color.lerp(Color::BLACK, alpha);
                cx.scene.push_rect(surface, overlay_color, 3, None);
            } else if press_val < -0.001 {
                let alpha = press_val.abs() * 0.5;
                let overlay_color = Color::from_srgb(1.0, 1.0, 1.0, alpha);
                composed_fill = bg_color.lerp(Color::WHITE, alpha);
                cx.scene.push_rect(surface, overlay_color, 3, None);
            }
        }

        // V-shaped checkmark, alpha driven by check_t.
        if check_t > 0.001 {
            let mark_color = if self.disabled && mechanical {
                theme.checkbox_disabled_mark()
            } else if self.disabled {
                theme.colors.surfaces.content
            } else if full_surface {
                let mut color = crate::core::appearance::contrasted_color(theme.colors.accents.primary, composed_fill, theme.is_dark());
                color.a *= check_t;
                color
            } else if mechanical {
                theme.desktop_selector_mark().with_alpha(check_t)
            } else {
                crate::core::paint::Color::from_srgb(1.0, 1.0, 1.0, check_t)
            };

            let inset = geom.checkmark_inset;
            let thickness = geom.checkmark_thickness;
            let leg_ratio = geom.checkmark_leg_ratio;

            let left_x = box_rect.x + inset;
            let right_x = box_rect.x + box_size - inset;
            let top_y = box_rect.y + inset;
            let bottom_y = box_rect.y + box_size - inset;

            if mark == CheckMark::Partial {
                cx.scene.push_line(
                    Point::new(left_x, (top_y + bottom_y) * 0.5),
                    Point::new(right_x, (top_y + bottom_y) * 0.5),
                    thickness,
                    mark_color,
                    glyph_layer,
                    None,
                );
            } else {
                let start = Point::new(left_x, top_y + (bottom_y - top_y) * 0.4);
                let knee = Point::new(left_x + (right_x - left_x) * leg_ratio, bottom_y);
                let end = Point::new(right_x, top_y);

                // Use the existing analytic contour's smooth core, with all glow disabled.
                let analytic = mechanical
                    && cx
                        .scene
                        .push_luminous_contour(
                            std::sync::Arc::from([start, knee, end]),
                            thickness,
                            mark_color,
                            LuminousContourAppearance::try_new(0.0, 0.0, 2.0).unwrap(),
                            LuminousContourFronts::empty(),
                            glyph_layer,
                            None,
                        )
                        .is_ok();

                if !analytic {
                    cx.scene.push_line(start, knee, thickness, mark_color, glyph_layer, None);
                    cx.scene.push_line(knee, end, thickness, mark_color, glyph_layer, None);
                }
            }
        }

        // SPEC-HAL-208 INV-C1: Paint label text after indicator
        if let Some(label_text) = &self.label {
            let font_size = theme.typography.font_size;
            let font = theme.ui_body(font_size);
            let run = font.shape(cx.text_engine, label_text);

            // Label X = indicator right edge + gap
            let label_x = rect.x + box_size + geom.label_gap;

            // SPEC-HAL-092/208 INV-B3: Baseline-aligned label text
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("checkbox caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
            let label_y = baseline_y - metrics.ascent;

            let text_color = theme.field_caption_color(self.disabled);
            cx.text_engine.draw(&run, label_x, label_y, text_color, LAYER_CONTENT + 2, cx.scene);
        }

        if integrated {
            cx.scene.end_clip();
        }
    }
}
