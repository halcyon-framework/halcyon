//! SpinBox's shared region measurement and stock presentation. Editing remains with its host.

use super::*;

/// The illustrated step compartment, separate from the accepted integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinPart {
    /// Increase compartment.
    Increment,
    /// Decrease compartment.
    Decrement,
}

/// A read-only integer spinner declaration with optional unit and caption.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpinBoxPreview {
    /// Accepted integer to format through the ordinary spinner owner.
    pub value:       i64,
    /// Optional inclusive lower bound used for natural measurement.
    pub min:         Option<i64>,
    /// Optional inclusive upper bound used for natural measurement.
    pub max:         Option<i64>,
    /// Optional passive unit.
    pub unit:        Option<String>,
    /// Optional trailing caption.
    pub label:       Option<String>,
    /// Explicit compartment under study.
    pub active_part: Option<SpinPart>,

    /// Optional explicit selection in the formatted integer's byte positions.
    /// A focused illustration uses the ordinary delegated text presentation.
    pub selection: Option<std::ops::Range<usize>>,
}

impl SpinBoxPreview {
    /// Declare an integer without supplying a product domain or a unit.
    pub fn new(value: i64) -> Self {
        Self {
            value,
            min: None,
            max: None,
            unit: None,
            label: None,
            active_part: None,
            selection: None,
        }
    }
}

pub(crate) struct SpinBoxGeometry {
    pub(crate) regions:   SpinBoxLayout,
    pub(crate) font_size: f32,
    pub(crate) padding_x: f32,
    pub(crate) size:      Size,
}

pub(crate) fn measure(
    theme: &crate::core::theme::Theme,
    engine: &mut dyn crate::core::text_engine::TextEngine,
    constraints: Constraints,
    domain: SpinBoxDomain,
    value_text: &str,
    unit: &Option<String>,
    label: &Option<String>,
    integrated: bool,
) -> SpinBoxGeometry {
    let geom = &theme.geometry.spin_box;
    let stepper_width = theme.desktop_spin_stepper_width().filter(|_| !integrated);
    let caption = theme.ui_body(theme.typography.font_size);
    let label_extent = label.as_ref().map_or(0.0, |text| caption.measure(engine, text).0 + geom.label_gap);
    let control_budget = (integrated && constraints.max_width.is_finite()).then(|| (constraints.max_width - label_extent).max(0.0));

    let height_font_size = if label.is_some() {
        theme.typography.input_font_size.max(theme.typography.font_size)
    } else {
        theme.typography.input_font_size
    };
    let metrics = theme.ui_value(height_font_size).metrics(engine);
    let line_height = crate::core::text_engine::compute_control_line_height(theme.typography.line_height, &metrics, theme.typography.baseline_offset);
    let stock_fit = theme
        .spin_control_fit()
        .filter(|_| !integrated && height_font_size == theme.typography.input_font_size);
    let height = stock_fit
        .map_or(geom.height.max(line_height + 2.0 * theme.geometry.text_field.padding_y), |fit| fit.natural_height(line_height))
        .clamp(constraints.min_height, constraints.max_height);

    // Choose a formatted endpoint by byte length (upper wins ties), or
    // the cached value when unbounded. Measure only that choice, then apply
    // the measured "999" floor and theme width; this is not a widest-glyph
    // or every-intermediate-value guarantee.
    let font_size = theme.typography.input_font_size;
    let font = theme.ui_value(font_size);
    let padding_x = if integrated { theme.data_view_text_padding() } else { theme.geometry.text_field.padding_x };
    let widest_value_text = match (domain.min, domain.max) {
        (Some(lo), Some(hi)) => {
            let lo_text = format!("{}", lo);
            let hi_text = format!("{}", hi);
            if hi_text.len() >= lo_text.len() { hi_text } else { lo_text }
        }
        (Some(v), None) | (None, Some(v)) => format!("{}", v),
        (None, None) => value_text.to_owned(),
    };

    let widest_text_w = if widest_value_text.is_empty() { 0.0 } else { font.measure(engine, &widest_value_text).0 };
    let floor_w = font.measure(engine, "999").0;
    let natural_value_width = (widest_text_w + padding_x * 2.0).max(floor_w + padding_x * 2.0).max(geom.value_width);
    let natural_unit_width = unit.as_ref().map_or(0.0, |unit| {
        let font = theme.ui_body((font_size - 1.0).max(1.0));
        (font.measure(engine, unit).0 + padding_x).max(28.0)
    });
    // Only the additive unit path honors the lower allocation after reserving
    // the independent caption. A loose maximum does not request expansion.
    let unit_control_width = unit.as_ref().map(|_| {
        let maximum = (constraints.max_width - label_extent).max(0.0);
        let minimum = if constraints.min_width.is_finite() {
            (constraints.min_width - label_extent).max(0.0).min(maximum)
        } else {
            0.0
        };
        let steps = stepper_width.unwrap_or(2.0 * geom.button_width);
        control_budget
            .unwrap_or((natural_value_width + natural_unit_width + steps).max(minimum))
            .min(maximum)
    });
    let (control_width, mut value, increment, decrement) = if let Some(stepper_width) = stepper_width {
        let width = unit_control_width.unwrap_or_else(|| (natural_value_width + stepper_width).min(constraints.max_width));
        // A narrow allocation still gives both the editor and stepper a share.
        let stepper = stepper_width.min(width * 0.5);
        let value_width = width - stepper;
        let midpoint = height * 0.5;
        (
            width,
            RectF::new(0.0, 0.0, value_width, height),
            RectF::new(value_width, 0.0, stepper, midpoint),
            RectF::new(value_width, midpoint, stepper, height - midpoint),
        )
    } else {
        let budget = unit_control_width.or(control_budget);
        let button_width = budget.map_or(geom.button_width, |width| geom.button_width.min(width * 0.5));
        let value_width = budget.map_or(natural_value_width, |width| (width - 2.0 * button_width).max(0.0));
        let increment_x = button_width + value_width;
        (
            increment_x + button_width,
            RectF::new(button_width, 0.0, value_width, height),
            RectF::new(increment_x, 0.0, button_width, height),
            RectF::new(0.0, 0.0, button_width, height),
        )
    };
    let unit_width = natural_unit_width.min((value.width - natural_value_width).max(0.0));
    let unit = RectF::new(value.right() - unit_width, value.y, unit_width, value.height);
    value.width -= unit_width;
    let size = Size::new((control_width + label_extent).min(constraints.max_width), height);
    let regions = SpinBoxLayout {
        width: size.width,
        control: RectF::new(0.0, 0.0, control_width, height),
        value,
        unit,
        increment,
        decrement,
        trailing_stepper: stepper_width.is_some(),
    };

    SpinBoxGeometry {
        regions,
        font_size,
        padding_x,
        size,
    }
}

pub(crate) struct SpinBoxVisual<'a> {
    pub(crate) regions:                     &'a SpinBoxLayout,
    pub(crate) value_text:                  &'a str,
    pub(crate) unit:                        &'a Option<String>,
    pub(crate) label:                       &'a Option<String>,
    pub(crate) disabled:                    bool,
    pub(crate) editing:                     bool,
    pub(crate) captured:                    bool,
    pub(crate) focused:                     bool,
    pub(crate) focus_cue:                   bool,
    pub(crate) pointer_captured:            bool,
    pub(crate) integrated:                  bool,
    pub(crate) hover_t:                     f32,
    pub(crate) focus_t:                     f32,
    pub(crate) pressed_region:              Option<HitRegion>,
    pub(crate) hovered_step:                Option<HitRegion>,
    pub(crate) last_hovered_step:           Option<HitRegion>,
    pub(crate) cell_hovered:                bool,
    pub(crate) cached_text_field_padding_x: f32,
}

impl SpinBoxVisual<'_> {
    pub(crate) fn paint(&self, theme: &crate::core::theme::Theme, cx: &mut PaintContext, rect: RectF) {
        let geom = &theme.geometry.spin_box;

        // SPEC-PM-009: derive physical edges from the laid-out regions.
        let control = self.regions.control.translate(rect.x, rect.y);
        let numeric_rect = self.regions.value.translate(rect.x, rect.y);
        let unit_rect = self.regions.unit.translate(rect.x, rect.y);
        let field_rect = RectF::new(numeric_rect.x, numeric_rect.y, numeric_rect.width + unit_rect.width, numeric_rect.height);
        let increment = self.regions.increment.translate(rect.x, rect.y);
        let decrement = self.regions.decrement.translate(rect.x, rect.y);

        // Snap the cached control edges to the physical grid for painting.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = snap_to_physical(control.x, scale);
        let by = snap_to_physical(control.y, scale);
        let br = snap_to_physical(control.right(), scale);
        let bb = snap_to_physical(control.bottom(), scale);
        let bh = bb - by;

        let disabled = self.disabled;
        let field_state = if disabled {
            ControlChromeState::Disabled
        } else if self.captured {
            ControlChromeState::Captured
        } else if self.focus_cue {
            ControlChromeState::Focused
        } else {
            ControlChromeState::Idle
        };
        let field_style = theme.input_chrome(field_state);
        let field_chrome = field_style.chrome;
        let button_state = if disabled { ControlChromeState::Disabled } else { ControlChromeState::Idle };
        let button_bg = theme
            .control_chrome(ControlChromeCategory::RaisedClickable, button_state, ControlValidationState::Neutral)
            .fill
            .unwrap_or(theme.colors.controls.background);
        let pressed_bg = self.pressed_region.map(|_| {
            theme
                .control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Pressed, ControlValidationState::Neutral)
                .fill
                .unwrap_or(theme.colors.controls.background_pressed)
        });
        let field_radius = theme.chrome_radius(ControlChromeCategory::RecessedEditable, theme.geometry.text_field.radius, false);

        // The layout cache supplies the three zone widths.
        let dec_x = snap_to_physical(decrement.x, scale);
        let val_x = snap_to_physical(field_rect.x, scale);
        let inc_x = snap_to_physical(increment.x, scale);
        let dec_w = val_x - dec_x;
        let inc_w = br - inc_x;

        let cell_integrated = self.integrated;
        let defaults = theme.stock_material_colors();
        let perimeter = !cell_integrated && theme.ordinary_control_focus() && theme.has_input_surface_recipe(&field_style);
        let shell_style = if perimeter { theme.ordinary_input_chrome(field_state) } else { theme.input_chrome(button_state) };
        let recipe = (!self.regions.trailing_stepper
            && !cell_integrated
            && theme.colors.controls.background == defaults.controls.background
            && theme.colors.surfaces.content == defaults.surfaces.content)
            .then(|| theme.input_surface_recipe(&shell_style))
            .flatten();

        let emphasized = matches!(field_state, ControlChromeState::Focused | ControlChromeState::Captured);
        if self.regions.trailing_stepper {
            let bounds = RectF::new(bx, by, br - bx, bh);
            let (face, radius, band) = if perimeter {
                let (face, radius) =
                    crate::widgets::text_field::paint_desktop_input_shell(cx, bounds, theme.geometry.text_field.radius, shell_style.chrome, emphasized, 0);
                let band = if disabled { field_style.affordance } else { theme.colors.surfaces.level2 };
                (face, radius, band)
            } else {
                let (face, radius) = crate::widgets::text_field::paint_bounded_input_surface(cx, bounds, &field_style, emphasized, None);
                (face, radius, button_bg)
            };
            self.paint_trailing_stepper(theme, cx, rect.pos(), face, radius, band, pressed_bg);
        } else if cell_integrated {
            cx.scene.begin_clip(rect, None);
            let fill = theme.integrated_editor_face(self.editing && emphasized, field_chrome.fill.unwrap_or(theme.colors.surfaces.content));
            cx.scene.push_rect(rect, fill, 2, None);

            let affordance = (field_state == ControlChromeState::Idle
                && !self.focused
                && !self.pointer_captured
                && !self.editing
                && !self.cell_hovered
                && self.pressed_region.is_none())
            .then(|| theme.integrated_input_affordance(&field_style))
            .flatten();

            for compartment in [
                RectF::new(bx + one_px, by + one_px, dec_w - one_px, bh - 2.0 * one_px),
                RectF::new(inc_x, by + one_px, inc_w - one_px, bh - 2.0 * one_px),
            ] {
                if let Some(gradient) = &affordance
                    && compartment.width > 0.0
                    && compartment.height > 0.0
                {
                    cx.scene.push_gradient_rect(compartment, 0.0, gradient, LAYER_CONTENT + 1, None);
                } else {
                    cx.scene.push_rect(compartment, button_bg, LAYER_CONTENT, None);
                }
            }
        } else if let Some(recipe) = &recipe {
            let (face, radius) = crate::widgets::text_field::paint_bounded_input_surface(cx, control, &shell_style, perimeter && emphasized, Some(recipe));

            if face.width > 0.0 && face.height > 0.0 {
                cx.scene.begin_clip(face, Some(RoundedCorners::uniform(radius)));
                for (left, right, seam, region) in [
                    (face.x, val_x, val_x - one_px, HitRegion::Decrement),
                    (inc_x, face.right(), inc_x, HitRegion::Increment),
                ] {
                    let compartment = RectF::new(left, face.y, (right - left).max(0.0), face.height);

                    if let Some(compartment) = compartment.intersection(&face) {
                        if self.pressed_region == Some(region)
                            && let Some(color) = pressed_bg
                        {
                            cx.scene.push_rect(compartment, color, LAYER_CONTENT + 4, None);
                        } else if perimeter && !disabled && self.hover_t > 0.0 {
                            let fill = shell_style.affordance.lerp(theme.colors.controls.background_hover, self.hover_t);
                            cx.scene.push_rect(compartment, fill, LAYER_CONTENT + 4, None);
                        } else if perimeter && !disabled {
                            cx.scene.push_rect(compartment, theme.colors.surfaces.level2, LAYER_CONTENT + 4, None);
                        } else {
                            cx.scene.push_gradient_rect(compartment, 0.0, &recipe.affordance, LAYER_CONTENT + 4, None);
                        }

                        let seam_width = if perimeter { snap_to_physical(1.0, scale).max(one_px) } else { one_px };
                        let seam_x = if region == HitRegion::Decrement { val_x - seam_width } else { seam };
                        let divider = RectF::new(seam_x, face.y, seam_width, face.height);
                        if let Some(divider) = divider.intersection(&compartment) {
                            let ink = if perimeter { theme.colors.borders.strong } else { shell_style.inner_edge };
                            cx.scene.push_rect(divider, ink, LAYER_CONTENT + 5, None);
                        }
                    }
                }
                cx.scene.end_clip();
                if perimeter && !disabled {
                    for (span, region) in [(face.x..val_x, HitRegion::Decrement), (inc_x..face.right(), HitRegion::Increment)] {
                        crate::widgets::text_field::paint_affordance_edges(
                            cx,
                            face,
                            radius,
                            span,
                            self.hover_t,
                            self.pressed_region == Some(region),
                            LAYER_CONTENT + 5,
                        );
                    }
                }
            }

            if !perimeter && emphasized {
                let cue = theme.ordinary_input_chrome(field_state).chrome;
                let padding = theme.geometry.text_field.padding_x;
                let left = snap_to_physical(val_x + padding, scale).max(face.x);
                let right = snap_to_physical(inc_x - padding, scale).min(face.right());
                let height = snap_to_physical(cue.focus_width, scale).max(one_px).min(face.height);

                if right > left && height > 0.0 {
                    cx.scene.push_rect(
                        RectF::new(left, face.bottom() - height, right - left, height),
                        cue.focus_color,
                        crate::core::paint::LAYER_FOCUS + 1,
                        None,
                    );
                }
            }
        } else {
            let border = theme.input_chrome(button_state).chrome.border_color;
            for (x, width, leading, pressed) in [
                (dec_x, dec_w, true, matches!(self.pressed_region, Some(HitRegion::Decrement))),
                (inc_x, inc_w, false, matches!(self.pressed_region, Some(HitRegion::Increment))),
            ] {
                if width <= 0.0 || bh <= 0.0 {
                    continue;
                }

                let radius = field_radius.clamp(0.0, width.min(bh) * 0.5);
                let corners = |r| {
                    if leading { RoundedCorners::new(r, 0.0, r, 0.0) } else { RoundedCorners::new(0.0, r, 0.0, r) }
                };

                cx.scene
                    .push_rounded_rect(RectF::new(x, by, width, bh), border, corners(radius), LAYER_CONTENT, None);

                // The fill reaches the numeric field edge, which owns the internal seam.
                let face = RectF::new(if leading { x + one_px } else { x }, by + one_px, (width - one_px).max(0.0), (bh - 2.0 * one_px).max(0.0));
                let fill = if pressed { pressed_bg.unwrap_or(button_bg) } else { button_bg };

                cx.scene
                    .push_rounded_rect(face, fill, corners((radius - one_px).max(0.0)), LAYER_CONTENT + 1, None);
            }
        }

        if recipe.is_none() && !self.regions.trailing_stepper {
            crate::widgets::text_field::paint_input_surface(cx, field_rect, &field_style, emphasized);
        }

        // The integrated path keeps its flat pressed feedback.
        if cell_integrated && let (Some(region), Some(pressed_bg)) = (self.pressed_region, pressed_bg) {
            match region {
                HitRegion::Decrement => {
                    let r = RectF::new(dec_x, by, dec_w, bh);
                    cx.scene.push_rect(r, pressed_bg, 4, None);
                }
                HitRegion::Increment => {
                    let r = RectF::new(inc_x, by, inc_w, bh);
                    cx.scene.push_rect(r, pressed_bg, 4, None);
                }
                HitRegion::Value => {}
            }
        }

        if !self.regions.trailing_stepper {
            let sym_color = if disabled { theme.disabled_control_ink() } else { theme.colors.typography.primary };
            let symbol_layer = if recipe.is_some() { LAYER_CONTENT + 6 } else { 6 };
            let centers = [decrement.center(), increment.center()];
            if perimeter {
                let half_width = 3.5_f32.min(decrement.width * 0.5);
                let half_height = 2.0_f32.min(control.height * 0.5);
                for (center, direction) in centers.into_iter().zip([1.0, -1.0]) {
                    paint_step_arrow(cx, center, half_width, half_height, direction, sym_color, symbol_layer);
                }
            } else {
                let width = decrement.width * 0.4;
                for center in centers {
                    cx.scene
                        .push_rect(RectF::new(center.x - width * 0.5, center.y - 1.0, width, 2.0), sym_color, symbol_layer, None);
                }
                let plus = increment.center();
                cx.scene
                    .push_rect(RectF::new(plus.x - 1.0, plus.y - width * 0.5, 2.0, width), sym_color, symbol_layer, None);
            }
        }

        // While the editor is inactive the host paints its cached value.
        let field_rect = numeric_rect;
        let font_size = theme.typography.input_font_size;
        let font = theme.ui_value(font_size);
        let metrics = font.metrics(cx.text_engine);
        let baseline_y = field_rect.y + compute_control_text_baseline_y(field_rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);

        if !self.editing {
            let run = font.shape(cx.text_engine, &self.value_text);
            let text_y = baseline_y - metrics.ascent;
            let value_color = if disabled { theme.disabled_control_ink() } else { theme.colors.typography.primary };
            if self.regions.trailing_stepper || self.unit.is_some() {
                let padding = self.cached_text_field_padding_x;
                let viewport = RectF::new(field_rect.x + padding, field_rect.y, field_rect.width - 2.0 * padding, field_rect.height);
                if viewport.width > 0.0 && viewport.height > 0.0 {
                    cx.scene.begin_clip(viewport, None);
                    cx.text_engine
                        .draw(&run, viewport.right() - run.width, text_y, value_color, SPIN_BOX_TEXT_LAYER, cx.scene);
                    cx.scene.end_clip();
                }
            } else {
                let text_w = run.width;
                let text_x = if perimeter {
                    field_rect.x + (field_rect.width - text_w - self.cached_text_field_padding_x).max(0.0)
                } else {
                    field_rect.x + (field_rect.width - text_w) * 0.5
                };
                cx.text_engine.draw(&run, text_x, text_y, value_color, SPIN_BOX_TEXT_LAYER, cx.scene);
            }
        }

        if let Some(unit) = &self.unit
            && unit_rect.width > 0.0
            && unit_rect.height > 0.0
        {
            let unit_font = theme.ui_body((font_size - 1.0).max(1.0));
            let run = unit_font.shape(cx.text_engine, unit);
            let metrics = unit_font.run_metrics(cx.text_engine, &run, None).expect("SpinBox unit metrics");
            let ink = if disabled { theme.disabled_control_ink() } else { theme.colors.typography.muted };
            cx.scene.begin_clip(unit_rect, None);
            cx.text_engine
                .draw(&run, unit_rect.x, baseline_y - metrics.ascent, ink, SPIN_BOX_TEXT_LAYER, cx.scene);
            cx.scene.end_clip();
        }

        // SPEC-HAL-208: Paint label text after control
        if let Some(label_text) = &self.label {
            let label_x = control.right() + geom.label_gap;
            let label_clip = if cell_integrated {
                None
            } else {
                // Only the allocated space after the numeric assembly
                // belongs to the standalone caption.
                RectF::new(label_x, rect.y, (rect.right() - label_x).max(0.0), rect.height).intersection(&cx.authoritative_rect_for_paint().unwrap_or(rect))
            };

            if cell_integrated || label_clip.is_some() {
                let font_size = theme.typography.font_size;
                let font = theme.ui_body(font_size);
                let run = font.shape(cx.text_engine, label_text);
                let metrics = font.run_metrics(cx.text_engine, &run, None).expect("SpinBox caption metrics");
                let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
                let label_y = baseline_y - metrics.ascent;
                let label_color = theme.field_caption_color(self.disabled);

                if let Some(clip) = label_clip {
                    cx.scene.begin_clip(clip, None);
                }
                cx.text_engine.draw(&run, label_x, label_y, label_color, SPIN_BOX_TEXT_LAYER, cx.scene);
                if label_clip.is_some() {
                    cx.scene.end_clip();
                }
            }
        }

        // Focus ring on the value field area only, not full widget
        if recipe.is_none() && !self.regions.trailing_stepper && !cell_integrated && !emphasized {
            let focus_t = self.focus_t;
            if focus_t > 0.001 {
                cx.scene.push_border_rounded_rect(
                    field_rect,
                    field_chrome.focus_color.with_alpha(focus_t),
                    field_chrome.focus_width,
                    crate::core::paint::RoundedCorners::uniform(field_radius),
                    crate::core::paint::LAYER_FOCUS + 1,
                    None,
                );
            }
        }

        if cell_integrated {
            cx.scene.end_clip();
        }
    }

    fn paint_trailing_stepper(
        &self,
        theme: &crate::core::theme::Theme,
        cx: &mut PaintContext,
        origin: Point,
        face: RectF,
        radius: f32,
        band: Color,
        pressed_fill: Option<Color>,
    ) {
        let snap = |value| snap_to_physical(value, cx.scale_factor);
        let x = snap(origin.x + self.regions.increment.x).max(face.x);
        let column = RectF::new(x, face.y, face.right() - x, face.height);
        if column.width <= 0.0 || column.height <= 0.0 {
            return;
        }

        let midpoint = snap(origin.y + self.regions.decrement.y).clamp(column.y, column.bottom());
        let stroke = snap(1.0).max(cx.one_px()).min(column.width);
        let hover_fill = band.lerp(theme.colors.controls.background_hover, self.hover_t);
        let arrow_ink = if self.disabled { theme.disabled_control_ink() } else { theme.colors.typography.primary };
        let hot_step = if self.cell_hovered { self.hovered_step } else { self.last_hovered_step };
        let rows = [
            (HitRegion::Increment, self.regions.increment, column.y, midpoint, -1.0),
            (HitRegion::Decrement, self.regions.decrement, midpoint, column.bottom(), 1.0),
        ];

        cx.scene.begin_clip(face, Some(RoundedCorners::uniform(radius)));
        cx.scene.push_rect(column, band, LAYER_CONTENT + 4, None);
        for (region, allocated, top, bottom, direction) in rows {
            let row = RectF::new(column.x, top, column.width, bottom - top);
            if row.height <= 0.0 {
                continue;
            }
            if let Some(fill) = pressed_fill.filter(|_| self.pressed_region == Some(region)) {
                cx.scene.push_rect(row, fill, LAYER_CONTENT + 4, None);
            } else if !self.disabled && hot_step == Some(region) && self.hover_t > 0.0 {
                cx.scene.push_rect(row, hover_fill, LAYER_CONTENT + 4, None);
            }

            let allocated = allocated.translate(origin.x, origin.y);
            let center = allocated.center();
            if let Some(mark) = allocated.intersection(&row) {
                let half_width = 3.5_f32.min(center.x - mark.x).min(mark.right() - center.x);
                let half_height = 2.0_f32.min(center.y - mark.y).min(mark.bottom() - center.y);
                paint_step_arrow(cx, center, half_width, half_height, direction, arrow_ink, LAYER_CONTENT + 6);
            }
        }

        // The horizontal rule stops at the single vertical seam.
        if face.x < column.x {
            cx.scene
                .push_rect(RectF::new(column.x, column.y, stroke, column.height), theme.colors.borders.strong, LAYER_CONTENT + 5, None);
        }
        let rule = RectF::new(column.x + stroke, midpoint, column.width - stroke, stroke.min(column.bottom() - midpoint));
        if midpoint > column.y && rule.width > 0.0 && rule.height > 0.0 {
            cx.scene.push_rect(rule, theme.desktop_separator(), LAYER_CONTENT + 5, None);
        }
        cx.scene.end_clip();
    }
}

pub(crate) struct PreparedSpinBox {
    pub(crate) geometry: SpinBoxGeometry,
    value_text:          String,
    selected_text:       Option<(super::super::text_field::visual::TextPreview, Box<super::super::text_field::visual::PreparedText>)>,
}

impl PreparedSpinBox {
    pub(crate) fn set_value(&mut self, value: i64, selection: Option<std::ops::Range<usize>>) {
        use std::fmt::Write;
        self.value_text.clear();
        write!(&mut self.value_text, "{value}").expect("writing a prepared scalar to a String");
        if let Some((content, _)) = &mut self.selected_text {
            content.selection = selection;
        }
    }

    pub(crate) fn new(
        theme: &crate::core::theme::Theme,
        engine: &mut dyn crate::core::text_engine::TextEngine,
        constraints: Constraints,
        content: &SpinBoxPreview,
    ) -> Self {
        let value_text = content.value.to_string();
        let geometry = measure(
            theme,
            engine,
            constraints,
            SpinBoxDomain {
                min:  content.min,
                max:  content.max,
                step: 1,
            },
            &value_text,
            &content.unit,
            &content.label,
            false,
        );
        let selected_text = content.selection.as_ref().map(|selection| {
            let mut display = super::super::text_field::visual::TextPreview::new(value_text.clone());
            display.alignment = crate::core::paragraph::TextAlign::Right;
            display.selection = Some(selection.clone());
            let prepared = super::super::text_field::visual::PreparedText::new_with_font(
                theme,
                engine,
                Constraints::tight(geometry.regions.value.size()),
                &display,
                theme.ui_value(theme.typography.input_font_size),
            );
            (display, Box::new(prepared))
        });
        Self {
            geometry,
            value_text,
            selected_text,
        }
    }

    pub(crate) fn paint(
        &self,
        theme: &crate::core::theme::Theme,
        cx: &mut PaintContext,
        rect: RectF,
        content: &SpinBoxPreview,
        disabled: bool,
        hover_t: f32,
        pressed: bool,
        focused: bool,
    ) {
        let active = content.active_part.map(|part| match part {
            SpinPart::Increment => HitRegion::Increment,
            SpinPart::Decrement => HitRegion::Decrement,
        });
        SpinBoxVisual {
            regions: &self.geometry.regions,
            value_text: &self.value_text,
            unit: &content.unit,
            label: &content.label,
            disabled,
            editing: focused && self.selected_text.is_some(),
            captured: pressed,
            focused,
            focus_cue: focused,
            pointer_captured: pressed,
            integrated: false,
            hover_t,
            focus_t: u8::from(focused) as f32,
            pressed_region: if pressed { active } else { None },
            hovered_step: active,
            last_hovered_step: active,
            cell_hovered: true,
            cached_text_field_padding_x: self.geometry.padding_x,
        }
        .paint(theme, cx, rect);
        if focused && let Some((display, prepared)) = &self.selected_text {
            prepared.paint_delegated(theme, cx, self.geometry.regions.value.translate(rect.x, rect.y), display, disabled, focused);
        }
    }
}
