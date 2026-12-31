//! One Button material, measurement and content path for live and inert callers.

use super::*;
use crate::core::{
    appearance::{ButtonPaintCase, ButtonVisualValues},
    text_engine::{TextEngine, UiText},
};

/// Authored content for a read-only stock Button illustration.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonPreview {
    /// Full caption and descriptive name.
    pub text: String,

    /// Optional stock action tone.
    pub tone: Option<ButtonTone>,

    /// Ordinary standalone content policy.
    pub presentation: ButtonPresentation,

    /// Optional registered symbol and its stock extent.
    pub icon: Option<(IconId, IconSize)>,

    /// Authored visual mark; it carries no action or selection authority.
    pub mark: ActionMark,
}

impl ButtonPreview {
    /// Declare an ordinary named button without an action or callback.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text:         text.into(),
            tone:         None,
            presentation: ButtonPresentation::default(),
            icon:         None,
            mark:         ActionMark::None,
        }
    }
}

pub(crate) struct ButtonMaterial<'a> {
    pub(crate) metrics: ButtonAppearanceMetrics,
    pub(crate) values:  &'a crate::core::appearance::ButtonPaintValues,
    pub(crate) layers:  &'a [crate::core::appearance::AppearanceLayer],
    pub(crate) case:    ButtonPaintCase,
}

impl<'a> ButtonMaterial<'a> {
    pub(crate) fn from_resolved(value: &'a ResolvedButtonAppearance) -> Self {
        Self {
            metrics: *value.metrics(),
            values:  value.paint_values(),
            layers:  value.composition(),
            case:    value.paint_case(),
        }
    }
    fn metrics(&self) -> ButtonAppearanceMetrics {
        self.metrics
    }
    fn radius(&self) -> f32 {
        self.values.radius
    }
    fn composition(&self) -> &[crate::core::appearance::AppearanceLayer] {
        self.layers
    }
}

pub(crate) struct PreparedButtonVisual {
    pub(crate) metrics: ButtonAppearanceMetrics,
    pub(crate) visual:  ButtonVisualValues,
    pub(crate) case:    ButtonPaintCase,
}

impl PreparedButtonVisual {
    pub(crate) fn prepare(theme: &Theme, tone: Option<ButtonTone>, case: ButtonPaintCase, cue: bool) -> Result<Self, ButtonAppearanceError> {
        let style = prepare_style(theme, &tone.map(RequestedButtonAppearance::Tone), ButtonInstanceAppearance::default(), false)?;
        let visual = style.visual(case, cue).map_err(ButtonAppearanceError::InvalidInput)?;

        Ok(Self {
            metrics: style.metrics(),
            visual,
            case,
        })
    }

    pub(crate) fn material(&self) -> ButtonMaterial<'_> {
        ButtonMaterial {
            metrics: self.metrics,
            values:  &self.visual.paint_values,
            layers:  &self.visual.composition,
            case:    self.case,
        }
    }
}

pub(super) fn prepare_style(
    theme: &Theme,
    requested: &Option<RequestedButtonAppearance>,
    instance: ButtonInstanceAppearance,
    material: bool,
) -> Result<PreparedButtonStyle, ButtonAppearanceError> {
    if let Some(RequestedButtonAppearance::Prepared(style, _)) = requested {
        return style.clone().with_instance(instance).map_err(ButtonAppearanceError::InvalidInput);
    }
    let contract = match requested {
        Some(RequestedButtonAppearance::ToolbarChrome(_, selection)) => {
            ButtonAppearanceContract::new(vec![AppearanceSelector::button()], selection.map(|fact| fact.owner)).map_err(ButtonAppearanceError::InvalidInput)?
        }
        _ => ButtonAppearanceContract::standard(),
    };
    let selector = AppearanceSelector::button();
    let configuration = ButtonAppearanceConfiguration::new(
        AppearanceConfigurationId {
            owner:      AppearanceConfigurationOwner::Framework,
            generation: 0,
        },
        contract.clone(),
        vec![ButtonAppearanceDefinition {
            selector: selector.clone(),
            values:   match requested {
                Some(RequestedButtonAppearance::InlineChrome) => theme.button_inline_appearance_values(&contract),
                Some(RequestedButtonAppearance::ToolbarChrome(tone, selection)) => {
                    theme.button_toolbar_appearance_values(&contract, *tone, selection.is_some_and(|fact| fact.selected))
                }
                Some(RequestedButtonAppearance::Tone(tone)) => theme.button_tone_appearance_values(&contract, *tone),
                _ if material => theme.button_material_appearance_values(&contract),
                _ => theme.button_appearance_values(&contract),
            },
        }],
        Vec::new(),
    )
    .map_err(ButtonAppearanceError::InvalidInput)?;
    configuration
        .prepare_style(selector, AppearanceFallbackPolicy::Reject)
        .map_err(ButtonAppearanceError::UnresolvedStyle)?
        .with_instance(instance)
        .map_err(ButtonAppearanceError::InvalidInput)
}

pub(crate) fn layout_padding(mut padding: Padding, stock_fit: bool) -> Padding {
    if stock_fit {
        padding.top = 0.0;
        padding.bottom = 0.0;
    }
    padding
}

pub(crate) fn caption_size(
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    font: UiText,
    text: Option<&str>,
    typography: Option<&crate::core::paragraph::TextStyle>,
    stock_fit: bool,
) -> Size {
    let metrics = font.metrics(text_engine);
    let line_height = compute_control_line_height(theme.typography.line_height, &metrics, theme.typography.baseline_offset);
    if let Some(text) = text {
        let run = font
            .shape_styled(text_engine, text, typography)
            .expect("UI-TYPOGRAPHY-INPUT: Button measurement failed");
        if typography.is_some() {
            Size::new(run.width, run.height)
        } else {
            Size::new(run.width.max(40.0), if stock_fit { line_height.max(run.height) } else { line_height })
        }
    } else {
        Size::new(40.0, line_height)
    }
}

pub(crate) struct ButtonMeasure {
    pub(crate) padding:        Padding,
    pub(crate) layout_padding: Padding,
    pub(crate) stock_fit:      bool,
    pub(crate) square:         bool,
    pub(crate) icon_only:      bool,
    pub(crate) child_size:     Size,
    pub(crate) caption_width:  f32,
    pub(crate) mark:           ActionMark,
    pub(crate) icon:           Option<IconSize>,
    pub(crate) icon_size:      IconSize,
}

pub(crate) struct ButtonBox {
    pub(crate) size:           Size,
    pub(crate) content_offset: (f32, f32),
    pub(crate) icon_inset:     Option<f32>,
}

pub(crate) fn measure_box(theme: &Theme, constraints: Constraints, input: ButtonMeasure) -> ButtonBox {
    let fit = theme.button_control_fit().filter(|_| input.stock_fit);
    let mark_width = if input.mark == ActionMark::None { 0.0 } else { IconSize::S.logical_px() + theme.spacing.s };
    let icon_extent = input.icon_size.logical_px();
    if input.icon_only {
        let ph = input.padding.left + input.padding.right;
        let pv = input.padding.top + input.padding.bottom;
        let content_height = input.child_size.height.max(icon_extent);
        let height = fit.map_or(content_height + pv, |fit| fit.natural_height(content_height));
        let width = if input.square { height } else { (input.child_size.height + pv).max(icon_extent + ph) };
        let size = constraints.constrain(Size::new(width + mark_width, height));

        return ButtonBox {
            size,
            content_offset: (0.0, 0.0),
            icon_inset: fit.map(|fit| fit.inset(size.height, content_height)),
        };
    }

    let content_slots = mark_width + input.icon.map_or(0.0, |size| size.logical_px() + theme.spacing.s);
    let content_height = if fit.is_some() && content_slots > 0.0 {
        input
            .child_size
            .height
            .max(input.icon.map_or(IconSize::S.logical_px(), |size| size.logical_px()))
    } else {
        input.child_size.height
    };
    let content = Size::new(input.caption_width + content_slots, content_height);
    let model = compute_box_model(content, Margins::zero(), Borders::none(), input.layout_padding);
    let height = fit.map_or(model.size.height, |fit| fit.natural_height(content_height));

    ButtonBox {
        size:           constraints.constrain(Size::new(model.size.width, height)),
        content_offset: model.content_offset,
        icon_inset:     None,
    }
}

pub(crate) struct ButtonFacePolicy<'a> {
    pub(crate) ordinary:       bool,
    pub(crate) desktop:        bool,
    pub(crate) champagne:      bool,
    pub(crate) skip_surface:   bool,
    pub(crate) material_image: Option<&'a crate::core::widget::ButtonSdfPaintImage>,
    pub(crate) outline_radius: Option<f32>,
}

pub(crate) fn paint_material(
    theme: &Theme,
    cx: &mut PaintContext,
    rect: RectF,
    key: SceneNodeKey,
    appearance: ButtonMaterial<'_>,
    policy: ButtonFacePolicy<'_>,
) {
    let ordinary = policy.ordinary;
    let desktop = policy.desktop;
    let champagne = policy.champagne;
    let scale = cx.scale_factor;
    let snap = |value| crate::core::math::snap_to_physical(value, scale);
    let paint_rect = if desktop {
        let (left, top) = (snap(rect.x), snap(rect.y));
        RectF::new(left, top, snap(rect.right()) - left, snap(rect.bottom()) - top)
    } else {
        rect
    };
    let default_relief = ordinary && !desktop;
    let radius = if ordinary || desktop {
        appearance.radius().min(paint_rect.width.max(0.0) * 0.5).min(paint_rect.height.max(0.0) * 0.5)
    } else {
        appearance.radius()
    };
    // SPEC-HAL-012 INV-012-GRAPHITE-PIXELS. Only the stock material has a
    // physical seam and bevel. Keep supplied logical widths authoritative.
    let graphite = default_relief && theme.borders.b1 == crate::core::theme::BorderSpec::default().b1;
    let pixel = cx.one_px().min(rect.width.min(rect.height).max(0.0) * 0.25);
    let bevel = if default_relief {
        appearance
            .composition()
            .iter()
            .find_map(|layer| match (&layer.role, &layer.primitive) {
                (AppearanceRole::Border, AppearancePrimitive::Stroke(stroke)) => Some(if graphite { 2.0 * pixel } else { stroke.width * 3.0 }),
                _ => None,
            })
            .unwrap_or(0.0)
            .min(rect.width.max(0.0) * 0.25)
            .min(rect.height.max(0.0) * 0.25)
    } else {
        0.0
    };

    let outline_radius = policy.outline_radius.unwrap_or(radius);
    // All five roles occupy distinct ordinary-paint Z values. Text stays
    // at its existing layer; decoration cannot enter overlay scope.
    for layer in appearance.composition() {
        let z = appearance_layer_z_index(layer.role);
        if layer.role == AppearanceRole::Surface && policy.skip_surface {
            // Preserve the live composition order: underlay, admitted face, border and cue.
            if let Some(image) = policy.material_image {
                cx.scene
                    .push_admitted_image(image.coverage, &image.binding, image.uv, Color::from_hex(0xFFFFFF), z, Some(key));
            }
            continue;
        }
        if champagne && layer.role == AppearanceRole::Border {
            // ChampagneV4's inset edge is part of the SDF face.
            continue;
        }
        // Only the framework default exposes its underlay as a bevel.
        // Prepared product surfaces and material images retain their full face.
        let (surface_rect, surface_radius) = if layer.role == AppearanceRole::Surface && default_relief {
            (RectF::new(rect.x + bevel, rect.y + bevel, rect.width - bevel * 2.0, rect.height - bevel * 2.0), (radius - bevel).max(0.0))
        } else {
            (paint_rect, radius)
        };
        match &layer.primitive {
            AppearancePrimitive::Surface(AppearanceSurface::Solid(color)) => {
                cx.scene.push_rounded_rect(
                    surface_rect,
                    *color,
                    RoundedCorners::uniform(surface_radius),
                    z,
                    (layer.role == AppearanceRole::Surface).then_some(key),
                );
            }
            AppearancePrimitive::Surface(AppearanceSurface::Gradient(gradient)) => {
                cx.scene
                    .push_gradient_rect(surface_rect, surface_radius, gradient.definition(), z, (layer.role == AppearanceRole::Surface).then_some(key));
            }
            AppearancePrimitive::Surface(AppearanceSurface::NinePatch(material)) => {
                let crate::core::appearance::AppearanceImageSource::Admitted(binding) = material.source() else {
                    unreachable!("Button rejects unadmitted NinePatch before publication");
                };
                cx.scene.push_admitted_surface_fill(
                    rect,
                    &SurfaceFill::NinePatch(material.with_source(binding.clone())),
                    z,
                    (layer.role == AppearanceRole::Surface).then_some(key),
                );
            }
            AppearancePrimitive::Stroke(stroke) => {
                let radius = if matches!(layer.role, AppearanceRole::Border | AppearanceRole::FocusCue) {
                    outline_radius
                } else {
                    appearance.radius()
                };
                let width = match layer.role {
                    AppearanceRole::Border if desktop => snap(stroke.width).max(cx.one_px()),
                    AppearanceRole::Border if graphite => pixel,
                    AppearanceRole::FocusCue if graphite && theme.ordinary_control_focus() => pixel,
                    _ => stroke.width,
                };
                if desktop && layer.role == AppearanceRole::FocusCue && theme.ordinary_control_focus() {
                    // SPEC-HAL-012 INV-012-DESKTOP-STATE. Keep the offset
                    // inside this control's allocation and away from adjacent edges.
                    let inset = 1.0_f32.min(paint_rect.width.min(paint_rect.height) * 0.125);
                    let cue = paint_rect.expand(-inset);
                    let width = width.min(cue.width.min(cue.height).max(0.0) * 0.5);
                    cx.scene
                        .push_border_rounded_rect(cue, stroke.color, width, RoundedCorners::uniform((radius - inset).max(0.0)), z, None);
                } else {
                    cx.scene
                        .push_border_rounded_rect(paint_rect, stroke.color, width, RoundedCorners::uniform(radius), z, None);
                }
            }
            AppearancePrimitive::Surface(AppearanceSurface::Image(image)) => {
                let crate::core::appearance::AppearanceImageSource::Admitted(binding) = &image.source else {
                    unreachable!("Button rejects unadmitted Image before publication");
                };
                cx.scene
                    .push_admitted_image(rect, binding, image.uv_rect, image.tint, z, (layer.role == AppearanceRole::Surface).then_some(key));
            }
        }
    }

    if desktop && appearance.case != ButtonPaintCase::Disabled {
        let inset = radius.max(1.0);
        let edge = snap(1.0).max(cx.one_px());
        let depth = snap(if appearance.case == ButtonPaintCase::Pressed { 2.0 } else { 1.0 }).max(cx.one_px());
        if paint_rect.width > 2.0 * inset && paint_rect.height > depth + 2.0 * edge {
            let color = if appearance.case == ButtonPaintCase::Pressed {
                Color::BLACK.with_alpha(0.5)
            } else {
                Color::WHITE.with_alpha(0.06)
            };
            cx.scene
                .push_rect(RectF::new(paint_rect.x + inset, paint_rect.y + edge, paint_rect.width - 2.0 * inset, depth), color, LAYER_CONTENT + 1, None);
        }
    }
}

pub(crate) struct ButtonContent<'a> {
    pub(crate) text:              &'a str,
    pub(crate) font:              UiText,
    pub(crate) typography:        Option<&'a crate::core::paragraph::TextStyle>,
    pub(crate) mark:              ActionMark,
    pub(crate) icon:              Option<IconId>,
    pub(crate) icon_size:         IconSize,
    pub(crate) icon_only:         bool,
    pub(crate) square_icon:       bool,
    pub(crate) stock_icon_inset:  Option<f32>,
    pub(crate) caption_alignment: TextAlign,
    pub(crate) text_offset_y:     f32,
}

impl ButtonContent<'_> {
    pub(crate) fn paint(&self, theme: &Theme, cx: &mut PaintContext, rect: RectF, appearance: ButtonMaterial<'_>, color: Color) {
        let (text, font, typography, mark, icon, icon_size) = (self.text, self.font, self.typography, self.mark, self.icon, self.icon_size);
        let content_color = color;
        if self.icon_only {
            self.paint_icon(theme, cx, rect, text, font, typography, &appearance, color);
            return;
        }
        let run = font
            .shape_styled(cx.text_engine, text, typography)
            .expect("UI-TYPOGRAPHY-INPUT: Button paint input failed");
        let glyph_size = IconSize::S.logical_px();
        let content_width = run.width
            + if mark == ActionMark::None { 0.0 } else { glyph_size + theme.spacing.s }
            + if icon.is_some() { icon_size.logical_px() + theme.spacing.s } else { 0.0 };
        let mut label_x = rect.x
            + match self.caption_alignment {
                TextAlign::Center => (rect.width - content_width) * 0.5,
                TextAlign::Left => appearance.metrics().padding.left,
                TextAlign::Right => rect.width - appearance.metrics().padding.right - content_width,
            };
        let metrics = font
            .run_metrics(cx.text_engine, &run, typography)
            .expect("UI-TYPOGRAPHY-INPUT: Button metrics failed");
        let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
        let label_y = baseline_y - metrics.ascent + self.text_offset_y;
        let mark_icon = match mark {
            ActionMark::On => Some(IconId::CHECK),
            ActionMark::Mixed => Some(IconId::MINUS),
            ActionMark::Off | ActionMark::None => None,
        };
        for (reserved, glyph, size) in [
            (mark != ActionMark::None, mark_icon, glyph_size),
            (icon.is_some(), icon, icon_size.logical_px()),
        ] {
            if let Some(glyph) = glyph.and_then(|id| cx.icon_registry.get_for_size(id, size)) {
                cx.scene
                    .push_icon(glyph, label_x, rect.center().y - size * 0.5, size, content_color, BUTTON_CONTENT_Z_INDEX);
            }
            if reserved {
                label_x += size + theme.spacing.s;
            }
        }
        cx.text_engine.draw(&run, label_x, label_y, content_color, BUTTON_CONTENT_Z_INDEX, cx.scene);
        draw_text_debug_overlay(cx.scene, rect, label_y, baseline_y + self.text_offset_y, &metrics, 100);
    }

    fn paint_icon(
        &self,
        theme: &Theme,
        cx: &mut PaintContext,
        rect: RectF,
        text: &str,
        font: UiText,
        typography: Option<&crate::core::paragraph::TextStyle>,
        appearance: &ButtonMaterial<'_>,
        color: Color,
    ) {
        let mut padding = appearance.metrics().padding;
        if self.square_icon {
            padding.left = padding.top;
            padding.right = padding.bottom;
        }
        if let Some(inset) = self.stock_icon_inset {
            padding.top = inset;
            padding.bottom = inset;
        }
        let content = RectF::new(
            rect.x + padding.left,
            rect.y + padding.top,
            (rect.width - padding.left - padding.right).max(0.0),
            (rect.height - padding.top - padding.bottom).max(0.0),
        );
        let (mark, icon, icon_size) = (self.mark, self.icon, self.icon_size);
        let glyph = IconSize::S.logical_px();
        let mark_slot = if mark == ActionMark::None { 0.0 } else { glyph + theme.spacing.s };
        let available_width = (content.width - mark_slot).max(0.0);
        if available_width <= 0.0 || content.height <= 0.0 {
            return;
        }
        let registered = icon.and_then(|id| cx.icon_registry.get(id));
        let mut fitted_style = typography.cloned();
        let mut fitted_font = font;
        fitted_font.size = typography.map_or(font.size, |style| style.font_size);
        let mut fallback = None;
        let ink_width = if registered.is_some() {
            icon_size.logical_px().min(available_width).min(content.height)
        } else {
            // Keep the existing baseline/offset owner and bound its actual glyph box.
            let center_y = rect.center().y + theme.typography.baseline_offset + self.text_offset_y;
            let available_height = (2.0 * (center_y - content.y).min(content.bottom() - center_y)).max(0.0);
            if available_height <= 0.0 {
                return;
            }
            let mut run = fitted_font
                .shape_styled(cx.text_engine, text, fitted_style.as_ref())
                .expect("Button descriptive content");
            let metrics = fitted_font
                .run_metrics(cx.text_engine, &run, fitted_style.as_ref())
                .expect("Button descriptive metrics");
            let glyph_height = metrics.ascent + metrics.descent;
            let height = if self.stock_icon_inset.is_some() { glyph_height } else { run.height.max(glyph_height) };
            let scale = (available_width / run.width.max(f32::MIN_POSITIVE))
                .min(available_height / height.max(f32::MIN_POSITIVE))
                .min(1.0);
            if scale < 1.0 {
                let original_size = fitted_font.size;
                fitted_font.size = (fitted_font.size * scale).next_down();
                if !fitted_font.size.is_finite() || fitted_font.size <= 0.0 {
                    return;
                }
                if let Some(style) = &mut fitted_style {
                    style.font_size = fitted_font.size;
                    style.cluster_gap = crate::core::text_shaper::ClusterGap::new(style.cluster_gap.value() * (fitted_font.size / original_size))
                        .expect("proportional validated cluster gap");
                }
                run = fitted_font
                    .shape_styled(cx.text_engine, text, fitted_style.as_ref())
                    .expect("Button fitted descriptive content");
            }
            let width = run.width;
            fallback = Some(run);
            width
        };
        let block_width = mark_slot + ink_width;
        let x = match self.caption_alignment {
            TextAlign::Center => rect.center().x - block_width * 0.5,
            TextAlign::Left => content.x,
            TextAlign::Right => content.right() - block_width,
        }
        .max(content.x)
        .min((content.right() - block_width).max(content.x));
        cx.scene.begin_clip(content, None);
        let mark_icon = match mark {
            ActionMark::On => Some(IconId::CHECK),
            ActionMark::Mixed => Some(IconId::MINUS),
            ActionMark::Off | ActionMark::None => None,
        };
        if let Some(mark) = mark_icon.and_then(|id| cx.icon_registry.get(id)) {
            let size = glyph.min(content.height);
            let mark = cx.icon_registry.presentation(mark, size);
            cx.scene
                .push_icon(mark, x, content.center().y - size * 0.5, size, color, BUTTON_CONTENT_Z_INDEX);
        }
        if let Some(icon) = registered {
            let icon = cx.icon_registry.presentation(icon, ink_width);
            cx.scene
                .push_icon(icon, x + mark_slot, content.center().y - ink_width * 0.5, ink_width, color, BUTTON_CONTENT_Z_INDEX);
        } else if let Some(run) = fallback {
            let metrics = fitted_font
                .run_metrics(cx.text_engine, &run, fitted_style.as_ref())
                .expect("Button fitted descriptive metrics");
            let baseline =
                rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset) + self.text_offset_y;
            cx.text_engine
                .draw(&run, x + mark_slot, baseline - metrics.ascent, color, BUTTON_CONTENT_Z_INDEX, cx.scene);
            draw_text_debug_overlay(cx.scene, rect, baseline - metrics.ascent, baseline, &metrics, 100);
        }
        cx.scene.end_clip();
    }
}
