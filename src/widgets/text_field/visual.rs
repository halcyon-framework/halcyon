//! Shared TextField stock visual operations. Input, document mutation and motion stay in TextField.

use super::*;

pub(crate) struct TextVisualFacts {
    pub(crate) ordinary_shell: bool,
    pub(crate) pointer_down:   bool,
    pub(crate) captured:       bool,
    pub(crate) focus_cue:      bool,
    pub(crate) enabled:        bool,
    pub(crate) hovered:        bool,
    pub(crate) feedback_shell: bool,
    pub(crate) validation:     ControlValidationState,
    pub(crate) composite:      bool,
    pub(crate) standalone:     bool,
    pub(crate) editable:       bool,
}

pub(crate) struct TextMaterial {
    pub(crate) style:        crate::core::theme::InputChrome,
    pub(crate) recipe:       Option<crate::core::theme::InputSurfaceRecipe>,
    pub(crate) state:        ControlChromeState,
    pub(crate) stock_editor: bool,
    pub(crate) desktop:      bool,
    pub(crate) text_layer:   u32,
}

impl TextVisualFacts {
    pub(crate) fn resolve(&self, t: &crate::core::theme::Theme) -> TextMaterial {
        let desktop = self.ordinary_shell && t.desktop_input_colors();
        let pointer_down = desktop && self.pointer_down;
        let state = if !self.enabled {
            ControlChromeState::Disabled
        } else if self.captured {
            ControlChromeState::Captured
        } else if self.focus_cue {
            ControlChromeState::Focused
        } else if pointer_down {
            ControlChromeState::Pressed
        } else if desktop && self.hovered {
            ControlChromeState::Hovered
        } else {
            ControlChromeState::Idle
        };
        let mut style = if self.ordinary_shell { t.ordinary_input_chrome(state) } else { t.input_chrome(state) };
        if pointer_down && self.enabled {
            style.chrome.fill = t.input_chrome(ControlChromeState::Pressed).chrome.fill;
        }
        if self.feedback_shell {
            t.apply_text_field_feedback(&mut style, state, self.validation);
        }
        let editor_recipe = (self.ordinary_shell && !self.composite && self.enabled && self.editable)
            .then(|| t.text_editor_surface_recipe(&style, state))
            .flatten();
        let stock_editor = editor_recipe.is_some();
        let recipe = editor_recipe.or_else(|| self.ordinary_shell.then(|| t.input_surface_recipe(&style)).flatten());
        let above_host = self.composite && self.standalone && t.has_input_surface_recipe(&style);
        let text_layer = TEXT_FIELD_TEXT_LAYER + u32::from(recipe.is_some() || above_host);

        TextMaterial {
            style,
            recipe,
            state,
            stock_editor,
            desktop,
            text_layer,
        }
    }
}

pub(crate) fn mark_band(theme: &crate::core::theme::Theme, baseline_y: f32, ascent: f32, descent: f32, stock_marks: bool, scale: f32) -> (f32, f32) {
    let caret_height = if stock_marks { theme.desktop_caret_height(ascent + descent) } else { ascent + descent };
    let glyph_correction = if stock_marks { crate::core::theme::TypographySpec::default().baseline_offset } else { 0.0 };
    let axis_y = baseline_y + (descent - ascent) * 0.5 - glyph_correction;
    let top = snap_to_physical(axis_y - caret_height * 0.5, scale);
    let bottom = snap_to_physical(axis_y + caret_height * 0.5, scale);

    (top, bottom - top)
}

/// One editable clip, retaining the normal text anchor and its clear terminal inset.
#[derive(Clone, Copy)]
pub(super) struct ValueViewport {
    pub rect: RectF,
    terminal: f32,
}

impl ValueViewport {
    pub fn fitted_offset(self, advance: f32, caret: f32, align: TextAlign) -> Option<f32> {
        let remaining = self.rect.width - (advance + caret);
        if remaining < 0.0 {
            return None;
        }
        Some(match align {
            TextAlign::Left => 0.0,
            TextAlign::Center => ((self.rect.width - self.terminal - advance) * 0.5).max(0.0).min(remaining),
            TextAlign::Right => remaining,
        })
    }
}

pub(super) fn aligned_x(viewport: ValueViewport, text_width: f32, caret: f32, align: TextAlign, scroll: f32) -> f32 {
    viewport.rect.x + viewport.fitted_offset(text_width, caret, align).unwrap_or(-scroll)
}

/// A caret belongs only to an actual boundary in the caller's fresh layout.
pub(crate) fn caret_x(boundaries: &[ClusterBoundary], byte: usize) -> Option<f32> {
    boundaries
        .iter()
        .find(|boundary| boundary.byte_start == byte)
        .map(|boundary| boundary.x_logical)
}

/// HAL-101: cover the clusters intersecting a validated half-open byte range.
/// An exact exclusive endpoint is already the right edge, not the next cluster.
pub(crate) fn selection_x(boundaries: &[ClusterBoundary], range: std::ops::Range<usize>) -> Option<(f32, f32)> {
    if range.start >= range.end {
        return None;
    }

    let first = boundaries
        .iter()
        .find(|boundary| boundary.byte_end > range.start && boundary.byte_start < range.end)?;
    let end = boundaries.iter().find(|boundary| boundary.byte_start >= range.end)?;

    Some((first.x_logical, end.x_logical))
}

pub(crate) fn leading_width(
    icon: Option<IconId>,
    icon_size: Option<f32>,
    width: f32,
    height: f32,
    padding_x: f32,
    padding_y: f32,
    font_size: f32,
    caret: f32,
) -> f32 {
    if icon.is_none() {
        return 0.0;
    }
    let size = icon_size
        .unwrap_or(font_size)
        .min((height - padding_y * 2.0).max(0.0))
        .min((width - padding_x * 3.0 - caret).max(0.0));

    if size > 0.0 { size + padding_x } else { 0.0 }
}

pub(super) fn viewport(
    rect: RectF,
    padding_x: f32,
    padding_y: f32,
    leading: f32,
    icon: Option<IconId>,
    affixes: &AffixGeometry,
    caret: f32,
    align: TextAlign,
) -> ValueViewport {
    let (mut value, clear) = if affixes.active() {
        let origin = affixes.inset + leading + affixes.prefix_extent;
        let value = RectF::new(
            rect.x + origin,
            rect.y + padding_y,
            (rect.width - origin - affixes.inset - affixes.suffix_extent).max(0.0),
            (rect.height - padding_y * 2.0).max(0.0),
        );
        let clear = affixes.suffix().map_or(affixes.inset, |run| affixes.suffix_extent - run.width);
        (value, clear)
    } else {
        let width = rect.width - padding_x * 2.0 - leading;

        (
            RectF::new(
                rect.x + padding_x + leading,
                rect.y + padding_y,
                if icon.is_some() { width.max(0.0) } else { width },
                if icon.is_some() {
                    (rect.height - padding_y * 2.0).max(0.0)
                } else {
                    rect.height - padding_y * 2.0
                },
            ),
            padding_x,
        )
    };
    // The advance keeps its existing anchor. Only its caret can use this clear
    // inset or pre-unit gap; any remainder stays inside the editable allocation.
    let terminal = if align == TextAlign::Left {
        0.0
    } else {
        caret.max(0.0).min(clear.max(0.0)).min((rect.right() - value.right()).max(0.0))
    };
    value.width = (value.width + terminal).max(0.0);

    ValueViewport { rect: value, terminal }
}

pub(crate) fn paint_icon(cx: &mut PaintContext, rect: RectF, icon: Option<IconId>, leading: f32, padding: f32, y_offset: f32, color: Color, recipe: bool) {
    if leading > 0.0
        && let Some(definition) = icon.and_then(|id| cx.icon_registry.get(id))
    {
        let size = leading - padding;
        let definition = cx.icon_registry.presentation(definition, size);
        let centered_top = (rect.height - size) * 0.5;
        let clearance = centered_top.max(0.0);
        let offset = y_offset.clamp(-clearance, clearance);
        cx.scene.begin_clip(rect, None);
        cx.scene.push_icon(
            definition,
            snap_to_physical(rect.x + padding, cx.scale_factor),
            snap_to_physical(rect.y + centered_top + offset, cx.scale_factor),
            size,
            color,
            LAYER_CONTENT + 2 + 2 * u32::from(recipe),
        );
        cx.scene.end_clip();
    }
}

pub(super) fn paint_affixes(
    theme: &crate::core::theme::Theme,
    cx: &mut PaintContext,
    rect: RectF,
    baseline: f32,
    layer: u32,
    enabled: bool,
    disabled_ink: Color,
    leading: f32,
    geometry: &AffixGeometry,
) {
    let ink = if enabled { theme.colors.typography.secondary } else { disabled_ink };
    let suffix = geometry.suffix();
    for (run, x) in [
        (geometry.prefix(), rect.x + geometry.inset + leading),
        (suffix, rect.right() - geometry.inset - suffix.map_or(0.0, |run| run.width)),
    ] {
        if let Some(run) = run
            && let Some(clip) = RectF::new(x, rect.y, run.width, rect.height).intersection(&rect)
        {
            cx.scene.begin_clip(clip, None);
            cx.text_engine.draw(run, x, baseline - run.ascent, ink, layer, cx.scene);
            cx.scene.end_clip();
        }
    }
}

pub(crate) fn field_metrics(theme: &crate::core::theme::Theme, engine: &mut dyn TextEngine, font: crate::core::text_engine::UiText) -> (f32, f32, f32, f32) {
    let metrics = font.metrics(engine);
    let line = crate::core::text_engine::compute_control_line_height(theme.typography.line_height, &metrics, theme.typography.baseline_offset);
    let height = theme
        .field_control_fit()
        .map_or(line + 2.0 * theme.geometry.text_field.padding_y, |fit| fit.natural_height(line));

    (metrics.ascent, metrics.descent, line, height)
}

pub(crate) fn natural_width(padding: f32, leading: f32, affixes: f32, value: f32, minimum_value: f32, caret: f32, minimum: f32) -> f32 {
    (padding * 2.0 + leading + affixes + value.max(minimum_value) + caret).max(minimum)
}

pub(crate) fn reveal_scroll(previous: f32, viewport: f32, content: f32, caret: f32, target: f32, margin: f32) -> f32 {
    let maximum = (content - viewport).max(0.0);
    let previous = previous.clamp(0.0, maximum);
    if viewport < caret {
        return previous;
    }
    if content <= viewport {
        return 0.0;
    }
    let margin = if viewport < margin * 2.0 + caret + 1.0 { 0.0 } else { margin };
    if target >= previous + margin && target <= previous + viewport - margin - caret {
        return previous;
    }
    let next = if target < previous + margin {
        (target - margin).max(0.0)
    } else {
        target + caret + margin - viewport
    };

    next.clamp(0.0, maximum)
}

pub(crate) fn paint_empty_caret(cx: &mut PaintContext, font_size: f32, x: f32, top: f32, background: TextBackgroundSpan, layer: u32) {
    let run = cx.text_engine.shape("\u{200B}", font_size);
    cx.text_engine
        .draw_with_backgrounds(&run, x, top, cx.theme.colors.typography.primary, vec![background], layer, cx.scene);
}

pub(crate) fn paint_runs(
    cx: &mut PaintContext,
    cache: &TextLayoutCache,
    text: &str,
    text_x: f32,
    baseline_y: f32,
    text_top_y: f32,
    content_color: Color,
    backgrounds: Vec<TextBackgroundSpan>,
    text_layer: u32,
) {
    // Attach the existing backgrounds once to the first visual
    // run, preserving the single-run scene and canonical control
    // baseline while a fallback face may have another ascent.
    let mut backgrounds = Some(backgrounds);
    let mut line_y = 0.0;
    for line in cache.lines() {
        let mut run_x = text_x;
        for face_run in &line.runs {
            let run = cache
                .shape_run(text, face_run, cx.text_engine)
                .expect("UI-TYPOGRAPHY-INPUT: TextField paint binding failed");
            let run_y = baseline_y + line_y - run.ascent;
            let mut run_backgrounds = backgrounds.take().unwrap_or_default();
            for background in &mut run_backgrounds {
                background.y_offset -= run_y - text_top_y;
            }
            cx.text_engine
                .draw_with_backgrounds(&run, run_x, run_y, content_color, run_backgrounds, text_layer, cx.scene);
            run_x += face_run.width;
        }
        line_y += line.height;
    }
}

pub(crate) fn paint_surface(
    theme: &crate::core::theme::Theme,
    integrated: bool,
    cx: &mut PaintContext,
    rect: RectF,
    style: &crate::core::theme::InputChrome,
    emphasized: bool,
    radius: Option<f32>,
    bound_radius: bool,
    recipe: Option<&crate::core::theme::InputSurfaceRecipe>,
) -> (RectF, f32) {
    let chrome = style.chrome;
    let scale = cx.scale_factor;
    let one_px = cx.one_px();
    let bx = snap_to_physical(rect.x, scale);
    let by = snap_to_physical(rect.y, scale);
    let br = snap_to_physical(rect.right(), scale);
    let bb = snap_to_physical(rect.bottom(), scale);
    let bw = br - bx;
    let bh = bb - by;

    if integrated {
        let fill = theme.integrated_editor_face(emphasized, chrome.fill.unwrap_or(theme.colors.surfaces.content));
        cx.scene.push_rect(RectF::new(bx, by, bw, bh), fill, LAYER_CONTENT + 2, None);
        return (RectF::new(bx, by, bw, bh), 0.0);
    }
    if recipe.is_some() && theme.ordinary_control_focus() {
        let radius = radius.unwrap_or(theme.geometry.text_field.radius);
        return paint_desktop_shell(theme, cx, RectF::new(bx, by, bw, bh), radius, chrome, emphasized, 0);
    }
    let edge_thick = if emphasized { (chrome.border_width * scale).round().max(1.0) / scale } else { one_px };
    let radius = radius.unwrap_or_else(|| theme.chrome_radius(ControlChromeCategory::RecessedEditable, theme.geometry.text_field.radius, false));
    let radius = if bound_radius { radius.clamp(0.0, bw.min(bh).max(0.0) * 0.5) } else { radius };

    let shell_layer = LAYER_CONTENT + u32::from(recipe.is_some());
    if let Some((offset, blur, color)) = recipe.as_ref().and_then(|_| theme.control_contact_shadow()) {
        cx.paint_drop_shadow_spread(RectF::new(bx, by, bw, bh), radius, offset, 0.0, blur, color, LAYER_CONTENT);
    }
    cx.scene
        .push_rounded_rect(RectF::new(bx, by, bw, bh), chrome.border_color, RoundedCorners::uniform(radius), shell_layer, None);
    // Capture occupies the inner band without moving the face or its contents.
    let inset = edge_thick + one_px;
    if edge_thick < inset {
        let inner = RectF::new(bx + edge_thick, by + edge_thick, (bw - edge_thick * 2.0).max(0.0), (bh - edge_thick * 2.0).max(0.0));
        if let Some(recipe) = recipe {
            cx.scene
                .push_gradient_rect(inner, (radius - edge_thick).max(0.0), &recipe.inner_edge, shell_layer + 1, cx.scene_key);
        } else {
            cx.scene
                .push_rounded_rect(inner, style.inner_edge, RoundedCorners::uniform((radius - edge_thick).max(0.0)), shell_layer + 1, cx.scene_key);
        }
    }
    let face = RectF::new(bx + inset, by + inset, (bw - 2.0 * inset).max(0.0), (bh - 2.0 * inset).max(0.0));
    if let Some(recipe) = recipe {
        cx.scene
            .push_gradient_rect(face, (radius - inset).max(0.0), &recipe.face, shell_layer + 2, None);
    } else {
        cx.scene.push_rounded_rect(
            face,
            chrome.fill.unwrap_or(theme.colors.surfaces.content),
            RoundedCorners::uniform((radius - inset).max(0.0)),
            shell_layer + 2,
            None,
        );
    }
    if emphasized {
        cx.scene.push_border_rounded_rect(
            RectF::new(bx, by, bw, bh),
            chrome.border_color,
            edge_thick,
            RoundedCorners::uniform(radius),
            crate::core::paint::LAYER_FOCUS + 1,
            None,
        );
    }
    (face, (radius - inset).max(0.0))
}

pub(crate) fn paint_desktop_shell(
    theme: &crate::core::theme::Theme,
    cx: &mut PaintContext,
    bounds: RectF,
    radius: f32,
    chrome: crate::core::theme::ControlChromeSpec,
    emphasized: bool,
    layer_offset: u32,
) -> (RectF, f32) {
    let extent = bounds.width.min(bounds.height).max(0.0);
    if extent == 0.0 {
        return (bounds, 0.0);
    }

    let radius = radius.clamp(0.0, extent * 0.5);
    let edge = graphite_input_edge(cx, extent).min(extent * 0.25);
    let face = chrome.fill.unwrap_or(theme.colors.surfaces.content);
    let corners = RoundedCorners::uniform(radius);
    cx.scene.push_rounded_rect(bounds, face, corners, layer_offset + LAYER_CONTENT + 3, None);
    let layer = layer_offset + if emphasized { crate::core::paint::LAYER_FOCUS + 1 } else { LAYER_CONTENT + 4 };
    cx.scene.push_border_rounded_rect(bounds, chrome.border_color, edge, corners, layer, None);
    let inner = bounds.expand(-edge);
    if emphasized {
        cx.scene
            .push_border_rounded_rect(inner, chrome.focus_color, edge, RoundedCorners::uniform((radius - edge).max(0.0)), layer + 1, None);
        return (inner.expand(-edge), (radius - 2.0 * edge).max(0.0));
    }
    (inner, (radius - edge).max(0.0))
}

/// Static single-line text content, independent of an editing document or history.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPreview {
    /// The ordinary TextField document, including its admitted Unicode and tabs.
    /// Caption and affix restrictions do not apply to this value. No edit policy is added.
    pub text:         String,
    /// Optional empty-value placeholder.
    pub placeholder:  Option<String>,
    /// Horizontal value alignment.
    pub alignment:    TextAlign,
    /// Optional stock leading symbol, for example SEARCH.
    pub leading_icon: Option<IconId>,
    /// Passive labels using the ordinary field's measured viewport.
    pub affixes:      TextAffixes,
    /// Half-open UTF-8 byte selection, drawn only for a focused illustration.
    /// Valid positions inside a shaping cluster cover that intersecting cluster.
    pub selection:    Option<std::ops::Range<usize>>,
    /// Optional static caret at a lawful shaped boundary, drawn only when focused.
    pub caret:        Option<usize>,
}

impl TextPreview {
    /// Declare text without creating an editor.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text:         text.into(),
            placeholder:  None,
            alignment:    TextAlign::Left,
            leading_icon: None,
            affixes:      TextAffixes::default(),
            selection:    None,
            caret:        None,
        }
    }

    pub(crate) fn valid_positions(&self) -> bool {
        use unicode_segmentation::UnicodeSegmentation;
        let legal = |byte: usize| byte == self.text.len() || self.text.grapheme_indices(true).any(|(start, _)| start == byte);
        self.selection
            .as_ref()
            .is_none_or(|range| range.start <= range.end && self.text.is_char_boundary(range.start) && self.text.is_char_boundary(range.end))
            && self.caret.is_none_or(legal)
    }
}

pub(crate) struct PreparedText {
    pub(crate) size: Size,
    cache:           TextLayoutCache,
    placeholder:     Option<TextLayoutCache>,
    affixes:         AffixGeometry,
    ascent:          f32,
    descent:         f32,
    padding_x:       f32,
    padding_y:       f32,
    leading:         f32,
}

impl PreparedText {
    pub(crate) fn new(theme: &crate::core::theme::Theme, engine: &mut dyn TextEngine, constraints: Constraints, content: &TextPreview) -> Self {
        let font = theme.ui_text(theme.typography.input_font_size, crate::platform::font_manager::DesktopFont::Regular);
        Self::new_with_font(theme, engine, constraints, content, font)
    }

    pub(crate) fn new_with_font(
        theme: &crate::core::theme::Theme,
        engine: &mut dyn TextEngine,
        constraints: Constraints,
        content: &TextPreview,
        font: crate::core::text_engine::UiText,
    ) -> Self {
        let geom = theme.geometry.text_field;
        let (ascent, descent, line, natural_height) = field_metrics(theme, engine, font);
        let height = natural_height.clamp(constraints.min_height, constraints.max_height);
        let padding_y = theme.field_control_fit().map_or(geom.padding_y, |fit| fit.inset(height, line));
        let padding_x = geom.padding_x;
        let mut cache = TextLayoutCache::new(theme.typography.input_font_size, theme.colors.typography.primary);
        cache.set_ui_text(font);
        cache.set_caret_thickness(theme.typography.caret_thickness);
        cache.rebuild(&content.text, 0, TextField::SINGLE_LINE_LAYOUT_WIDTH, engine);
        let placeholder = content.placeholder.as_ref().map(|text| {
            let mut placeholder = TextLayoutCache::new(theme.typography.input_font_size, theme.colors.typography.primary);
            placeholder.set_ui_text(font);
            placeholder.set_caret_thickness(theme.typography.caret_thickness);
            placeholder.rebuild(text, 0, TextField::SINGLE_LINE_LAYOUT_WIDTH, engine);
            placeholder
        });
        let measured = AffixRuns::measure(&content.affixes, theme, engine);
        let affix_extent = measured.as_ref().map_or(0.0, |runs| runs.natural_extent(geom.padding_x));
        let value_width = cache.boundaries().last().map_or(0.0, |boundary| boundary.x_logical);
        let natural_leading = leading_width(
            content.leading_icon,
            None,
            f32::INFINITY,
            height,
            padding_x,
            padding_y,
            theme.typography.input_font_size,
            theme.typography.caret_thickness,
        );
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            natural_width(padding_x, natural_leading, affix_extent, value_width, geom.min_hit_size, theme.typography.caret_thickness, constraints.min_width)
        };
        let leading =
            leading_width(content.leading_icon, None, width, height, padding_x, padding_y, theme.typography.input_font_size, theme.typography.caret_thickness);
        let mut affixes = AffixGeometry::default();
        affixes.install(measured);
        affixes.fit(width, padding_x, leading, geom.padding_x, theme.typography.caret_thickness);

        Self {
            size: Size::new(width, height),
            cache,
            placeholder,
            affixes,
            ascent,
            descent,
            padding_x,
            padding_y,
            leading,
        }
    }

    pub(crate) fn paint(
        &self,
        theme: &crate::core::theme::Theme,
        cx: &mut PaintContext,
        rect: RectF,
        content: &TextPreview,
        disabled: bool,
        hovered: bool,
        pressed: bool,
        focused: bool,
    ) {
        let material = TextVisualFacts {
            ordinary_shell: true,
            pointer_down: pressed,
            captured: pressed,
            focus_cue: focused,
            enabled: !disabled,
            hovered,
            feedback_shell: !disabled,
            validation: ControlValidationState::Neutral,
            composite: false,
            standalone: true,
            editable: true,
        }
        .resolve(theme);
        paint_surface(theme, false, cx, rect, &material.style, focused, None, false, material.recipe.as_ref());
        let ink = material.style.chrome.content_color;
        self.paint_content(
            theme,
            cx,
            rect,
            content,
            disabled,
            focused,
            ink,
            material.text_layer,
            material.stock_editor,
            material.desktop,
            material.recipe.is_some(),
        );
    }

    pub(crate) fn paint_delegated(
        &self,
        theme: &crate::core::theme::Theme,
        cx: &mut PaintContext,
        rect: RectF,
        content: &TextPreview,
        disabled: bool,
        focused: bool,
    ) {
        let material = TextVisualFacts {
            ordinary_shell: false,
            pointer_down:   false,
            captured:       focused,
            focus_cue:      false,
            enabled:        !disabled,
            hovered:        false,
            feedback_shell: false,
            validation:     ControlValidationState::Neutral,
            composite:      true,
            standalone:     true,
            editable:       true,
        }
        .resolve(theme);
        self.paint_content(
            theme,
            cx,
            rect,
            content,
            disabled,
            focused,
            material.style.chrome.content_color,
            material.text_layer,
            false,
            material.desktop,
            false,
        );
    }

    fn paint_content(
        &self,
        theme: &crate::core::theme::Theme,
        cx: &mut PaintContext,
        rect: RectF,
        content: &TextPreview,
        disabled: bool,
        focused: bool,
        ink: Color,
        text_layer: u32,
        stock_marks: bool,
        desktop: bool,
        recipe: bool,
    ) {
        paint_icon(cx, rect, content.leading_icon, self.leading, self.padding_x, 0.0, ink, recipe);
        let baseline = rect.y + compute_control_text_baseline_y(rect.height, self.ascent, self.descent, theme.typography.baseline_offset);
        paint_affixes(theme, cx, rect, baseline, text_layer, !disabled, ink, self.leading, &self.affixes);
        let value_viewport =
            viewport(rect, self.padding_x, self.padding_y, self.leading, content.leading_icon, &self.affixes, self.cache.caret_thickness(), content.alignment);
        let viewport = value_viewport.rect;
        if viewport.width <= 0.0 || viewport.height <= 0.0 {
            return;
        }
        let top = baseline - self.ascent;
        let (mark_y, mark_height) = mark_band(theme, baseline, self.ascent, self.descent, stock_marks, cx.scale_factor);
        let boundaries = self.cache.boundaries();
        let width = boundaries.last().map_or(0.0, |boundary| boundary.x_logical);
        let caret_x = content.caret.and_then(|byte| caret_x(boundaries, byte));
        let selected = content.selection.as_ref().and_then(|range| selection_x(boundaries, range.clone()));
        let target = if content.caret.is_some() {
            caret_x
        } else {
            selected.map(|(_, end)| end).or_else(|| content.selection.is_none().then_some(width))
        };
        let scroll = target.map_or(0.0, |target| {
            reveal_scroll(0.0, viewport.width, self.cache.content_width(), self.cache.caret_thickness(), target, theme.typography.caret_margin)
        });
        let x = aligned_x(value_viewport, width, self.cache.caret_thickness(), content.alignment, scroll);
        let mut backgrounds = Vec::new();
        if focused && !disabled {
            if let Some((left, right)) = selected {
                if right - left > 0.01 {
                    backgrounds.push(TextBackgroundSpan {
                        x_offset: left,
                        y_offset: mark_y - top,
                        width:    right - left,
                        height:   mark_height,
                        color:    theme.input_chrome(ControlChromeState::Idle).selection,
                    });
                }
            }
            if let Some(caret) = caret_x {
                backgrounds.push(TextBackgroundSpan {
                    x_offset: caret,
                    y_offset: mark_y - top,
                    width:    theme.typography.caret_thickness,
                    height:   mark_height,
                    color:    theme.input_chrome(ControlChromeState::Idle).caret,
                });
            }
        }
        cx.scene.begin_clip(viewport, None);
        if content.text.is_empty() {
            if let (Some(cache), Some(text)) = (&self.placeholder, &content.placeholder) {
                let width = cache.content_width() - cache.caret_thickness();
                let color = if desktop && disabled {
                    ink.with_alpha(theme.typography.placeholder_opacity)
                } else {
                    theme.text_editor_placeholder_color(stock_marks)
                };
                paint_runs(
                    cx,
                    cache,
                    text,
                    aligned_x(value_viewport, width, cache.caret_thickness(), content.alignment, 0.0),
                    baseline,
                    top,
                    color,
                    Vec::new(),
                    text_layer,
                );
            }
            if let Some(background) = backgrounds.into_iter().next() {
                paint_empty_caret(cx, theme.typography.input_font_size, x, top, background, text_layer);
            }
        } else {
            paint_runs(cx, &self.cache, &content.text, x, baseline, top, ink, backgrounds, text_layer);
        }
        cx.scene.end_clip();
    }
}
