//! Shared radio member presentation, independent of the group reducer.

use super::*;
use crate::core::{text_engine::TextEngine, theme::Theme};

pub(crate) struct RadioVisual<'a> {
    pub(crate) label:    Option<&'a str>,
    pub(crate) checked:  bool,
    pub(crate) disabled: bool,
    pub(crate) focused:  bool,
    pub(crate) active:   bool,
    pub(crate) hover_t:  f32,
    pub(crate) captured: bool,
}

pub(crate) fn measure(theme: &Theme, text: &mut dyn TextEngine, label: Option<&str>, constraints: Constraints) -> Size {
    let (natural, _) = crate::widgets::checkbox::visual::measure(theme, text, label, constraints);
    Size::new(if constraints.max_width.is_finite() { constraints.max_width } else { natural.width }, natural.height)
}

pub(crate) fn member_size(theme: &Theme, text: &mut dyn TextEngine, label: Option<&str>) -> Size {
    let indicator = theme.geometry.checkbox.size;
    let Some(label) = label else {
        return Size::new(indicator, indicator);
    };
    let font = theme.ui_body(theme.typography.font_size);
    let run = font.shape(text, label);
    let metrics = font.run_metrics(text, &run, None).expect("radio group caption metrics");

    Size::new(indicator + theme.geometry.checkbox.label_gap + run.width, indicator.max(run.height).max(metrics.line_height))
}

pub(crate) fn paint_member(theme: &Theme, cx: &mut PaintContext, allocation: RectF, member: RectF, visual: &RadioVisual<'_>, clipped: bool) {
    if clipped {
        let Some(clip) = member.intersection(&allocation).filter(|clip| clip.width > 0.0 && clip.height > 0.0) else {
            return;
        };
        cx.scene.begin_clip(clip, None);
    }
    visual.paint(theme, cx, member);
    if clipped {
        cx.scene.end_clip();
    }
}

impl RadioVisual<'_> {
    pub(crate) fn paint(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF) {
        let geom = &theme.geometry.checkbox; // Reuse checkbox geometry for radio

        // Radio circle is square-bounded, centered vertically in rect
        let circle_size = geom.size;
        let circle_y = rect.y + (rect.height - circle_size) / 2.0;
        let circle_rect = RectF::new(rect.x, circle_y, circle_size, circle_size);

        let focused = !self.disabled && self.focused;

        // Pressed tint remains independent of the framework's focus-cue eligibility.
        let (bg_color, border_color) = if self.disabled {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        } else if self.active || focused {
            (theme.colors.surfaces.content, theme.colors.borders.focus)
        } else {
            let hover_border = theme.colors.borders.default.lerp(theme.colors.borders.focus, self.hover_t);
            (theme.colors.surfaces.content, hover_border)
        };

        // Circular radius = half the size
        let outer_radius = circle_size * geom.checkmark_leg_ratio;
        let border_thickness = geom.border_thickness;

        let mechanical = theme.ordinary_radio();
        let stock_focus = mechanical && theme.ordinary_control_focus();

        if mechanical {
            let hover = if self.disabled { 0.0 } else { self.hover_t };
            let pressed = if self.active { 1.0 } else { 0.0 };
            let checked = if self.checked { 1.0 } else { 0.0 };
            let mut recipe = theme.checkbox_recipe(checked, hover, pressed, self.disabled);
            if !self.disabled && focused && !stock_focus {
                recipe.edge = if self.active || (focused && !stock_focus) {
                    theme.colors.borders.focus
                } else {
                    recipe.edge.lerp(theme.colors.borders.focus, hover)
                };
            }

            if let Some((offset, blur, color)) = theme.control_contact_shadow() {
                cx.paint_drop_shadow_spread(circle_rect, outer_radius, offset, 0.0, blur, color, LAYER_CONTENT);
            }
            crate::widgets::checkbox::paint_binary_indicator_with_theme(theme, cx, circle_rect, outer_radius, &recipe, LAYER_CONTENT + 1);
            if stock_focus && focused && !self.captured {
                cx.paint_control_focus(circle_rect, outer_radius, geom.checkmark_inset, false, LAYER_CONTENT + 5);
            }
        } else {
            // The existing circle border carries the qualified indicator tint.
            let stack = DecorationStack::background(bg_color, outer_radius).with_border(BorderStyle::new(border_thickness, border_color, outer_radius));
            let deco_state = DecorationState {
                focused:    false,
                focus_t:    0.0,
                hover_t:    0.0,
                draw_hover: false,
            };
            stack.paint(cx.scene, circle_rect, deco_state, LAYER_CONTENT);
        }

        // Draw selection dot if checked (widget-specific glyph)
        if self.checked {
            let dot_color = if self.disabled { theme.colors.typography.muted } else { theme.colors.accents.primary };

            let inset = geom.checkmark_inset;
            let dot_size = circle_size - inset - inset;
            let dot_rect = RectF::new(circle_rect.x + inset, circle_rect.y + inset, dot_size, dot_size);
            let dot_radius = dot_size * geom.checkmark_leg_ratio;

            if mechanical {
                let dot = theme.radio_dot(self.disabled);
                cx.scene.push_gradient_rect(dot_rect, dot_radius, &dot, LAYER_CONTENT + 4, None);
            } else {
                cx.scene
                    .push_rounded_rect(dot_rect, dot_color, RoundedCorners::uniform(dot_radius), LAYER_CONTENT + 2, None);
            }
        }

        // SPEC-HAL-208 INV-C1: Paint label text after indicator
        if let Some(label_text) = self.label {
            let font_size = theme.typography.font_size;
            let font = theme.ui_body(font_size);
            let run = font.shape(cx.text_engine, label_text);

            let label_x = rect.x + circle_size + geom.label_gap;

            // SPEC-HAL-092/208 INV-B3: Baseline-aligned label text
            let metrics = font.run_metrics(cx.text_engine, &run, None).expect("radio caption metrics");
            let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
            let label_y = baseline_y - metrics.ascent;

            let text_color = theme.field_caption_color(self.disabled);
            cx.text_engine.draw(&run, label_x, label_y, text_color, LAYER_CONTENT + 2, cx.scene);
        }
    }
}
