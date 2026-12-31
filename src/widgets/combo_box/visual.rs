//! Shared closed ComboBox measurement and visuals. Popup admission and editing remain in ComboBox.

use super::*;

/// Adapt an admitted command trigger's facts to the common selector painter.
/// ComboBox constructs its visual directly from its measured editor state.
pub(in crate::widgets) fn paint_command_trigger(
    theme: &Theme,
    cx: &mut PaintContext,
    rect: RectF,
    label: &str,
    enabled: bool,
    hovered: bool,
    open: bool,
    layer: ZIndex,
) {
    let facts = cx.appearance_facts();
    let visual = SelectorVisual {
        affordance_width: theme.geometry.combo_box.affordance_width,
        integrated: false,
        selected: None,
        frosted: false,
        enabled,
        text_input_enabled: false,
        cell_hovered: hovered,
        row_hovered: false,
        pointer_captured: facts.is_some_and(|facts| facts.pointer_captured()),
        captured: cx.has_capture(),
        focus_cue: cx.has_focus_cue(),
        focused: cx.is_focused(),
        unadorned_focus: facts.is_some_and(|facts| facts.focused() && !facts.keyboard_captured() && !facts.pointer_captured()),
        input_background: if open && !label.is_empty() { InputBgState::Browsing } else { InputBgState::Default },
        popup_open: open,
        popup_reveal: false,
        joined: None,
        desktop_menu_layout: true,
        hover_surface_on_closed_focus: false,
        leading_width: 0.0,
        control_text_padding: theme.geometry.text_field.padding_x,
        leading_icon: None,
        leading_icon_size: None,
        leading_inset_y: 0.0,
        leading_icon_y_offset: 0.0,
        text: label,
        marks: None,
        ghost_completion: None,
        chevron_half_extents: None,
    };
    visual.paint(theme, cx, rect, layer);
}

/// A closed selector offer using ordinary stable OptionIds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorPreview {
    /// Ordered real identities and their literal captions.
    pub items:        Vec<(OptionId, String)>,
    /// Accepted visual identity or no current value.
    pub current:      Option<OptionId>,
    /// Optional stock leading symbol.
    pub leading_icon: Option<IconId>,
}

impl SelectorPreview {
    /// Declare an offer and its accepted identity. ControlPreview checks membership.
    pub fn new(items: Vec<(OptionId, String)>, current: Option<OptionId>) -> Self {
        Self {
            items,
            current,
            leading_icon: None,
        }
    }

    pub(crate) fn caption(&self) -> &str {
        self.current
            .and_then(|id| self.items.iter().find(|(candidate, _)| *candidate == id))
            .map_or("", |(_, label)| label)
    }
}

pub(crate) struct SelectorGeometry {
    pub(crate) size: Size,
    affordance:      f32,
    padding:         f32,
    leading:         f32,
    inset:           f32,
}

pub(crate) fn natural_width(content: f32, padding: f32, affordance: f32, leading: f32, constraints: Constraints) -> f32 {
    let intrinsic = padding * 2.0 + content.max(MIN_TEXT_AREA) + affordance + leading;

    if constraints.max_width.is_finite() {
        constraints.max_width.max(constraints.min_width)
    } else {
        intrinsic.max(constraints.min_width)
    }
}

pub(crate) fn leading_width(icon: Option<IconId>, icon_size: Option<f32>, available: Size, inset_y: f32, theme: &Theme) -> f32 {
    if icon.is_none() {
        return 0.0;
    }
    let geom = theme.geometry.text_field;
    let Some(size) = icon_size else {
        return theme.typography.input_font_size + geom.padding_x;
    };
    let icon_width = available.width - theme.geometry.combo_box.affordance_width - geom.padding_x * 3.0 - theme.typography.caret_thickness;
    let size = size.min((available.height - inset_y * 2.0).max(0.0)).min(icon_width.max(0.0));

    if size > 0.0 { size + geom.padding_x } else { 0.0 }
}

pub(crate) fn measure(theme: &Theme, engine: &mut dyn TextEngine, constraints: Constraints, content: &SelectorPreview) -> SelectorGeometry {
    let geom = theme.geometry.text_field;
    let (_, _, line, natural_height) = super::super::text_field::visual::field_metrics(theme, engine, theme.ui_body(theme.typography.input_font_size));
    let fit = theme.field_control_fit();
    let height = natural_height.clamp(constraints.min_height, constraints.max_height);
    let inset = fit.map_or(geom.padding_y, |fit| fit.inset(height, line));
    let padding = geom.padding_x;
    let affordance = theme.geometry.combo_box.affordance_width;
    let font = theme.ui_body(theme.typography.font_size);
    let widest = content.items.iter().map(|(_, label)| font.measure(engine, label).0).fold(0.0_f32, f32::max);
    let natural_leading = leading_width(content.leading_icon, None, Size::new(f32::INFINITY, height), inset, theme);
    let width = natural_width(widest, padding, affordance, natural_leading, constraints);
    let leading = leading_width(content.leading_icon, None, Size::new(width, height), inset, theme);

    SelectorGeometry {
        size: Size::new(width, height),
        affordance,
        padding,
        leading,
        inset,
    }
}

impl SelectorGeometry {
    pub(crate) fn paint(
        &self,
        theme: &Theme,
        cx: &mut PaintContext,
        rect: RectF,
        content: &SelectorPreview,
        disabled: bool,
        hovered: bool,
        pressed: bool,
        focused: bool,
    ) {
        SelectorVisual {
            affordance_width: self.affordance,
            integrated: false,
            selected: None,
            frosted: false,
            enabled: !disabled,
            text_input_enabled: false,
            cell_hovered: hovered,
            row_hovered: false,
            pointer_captured: false,
            captured: pressed,
            focus_cue: focused,
            focused,
            unadorned_focus: focused && !pressed,
            input_background: if pressed { InputBgState::Browsing } else { InputBgState::Default },
            popup_open: pressed,
            popup_reveal: false,
            joined: None,
            desktop_menu_layout: true,
            hover_surface_on_closed_focus: false,
            leading_width: self.leading,
            control_text_padding: self.padding,
            leading_icon: content.leading_icon,
            leading_icon_size: None,
            leading_inset_y: self.inset,
            leading_icon_y_offset: 0.0,
            text: content.caption(),
            marks: None,
            ghost_completion: None,
            chevron_half_extents: None,
        }
        .paint(theme, cx, rect, 0);
    }
}

pub(super) struct SelectorVisual<'a> {
    pub(super) affordance_width:              f32,
    pub(super) integrated:                    bool,
    pub(super) selected:                      Option<&'a InputSurfaceAppearance>,
    pub(super) frosted:                       bool,
    pub(super) enabled:                       bool,
    pub(super) text_input_enabled:            bool,
    pub(super) cell_hovered:                  bool,
    pub(super) row_hovered:                   bool,
    pub(super) pointer_captured:              bool,
    pub(super) captured:                      bool,
    pub(super) focus_cue:                     bool,
    pub(super) focused:                       bool,
    pub(super) unadorned_focus:               bool,
    pub(super) input_background:              InputBgState,
    pub(super) popup_open:                    bool,
    pub(super) popup_reveal:                  bool,
    pub(super) joined:                        Option<PopupGeometry>,
    pub(super) desktop_menu_layout:           bool,
    pub(super) hover_surface_on_closed_focus: bool,
    pub(super) leading_width:                 f32,
    pub(super) control_text_padding:          f32,
    pub(super) leading_icon:                  Option<IconId>,
    pub(super) leading_icon_size:             Option<f32>,
    pub(super) leading_inset_y:               f32,
    pub(super) leading_icon_y_offset:         f32,
    pub(super) text:                          &'a str,
    pub(super) marks:                         Option<(&'a ChoiceItemPresentation, &'a MeasuredChoiceItem, ChoiceMarkSlots)>,
    pub(super) ghost_completion:              Option<&'a str>,
    pub(super) chevron_half_extents:          Option<Size>,
}

impl SelectorVisual<'_> {
    pub(super) fn paint(&self, t: &Theme, cx: &mut PaintContext, rect: RectF, layer_offset: ZIndex) {
        let aw = self.affordance_width;
        let cell_integrated = self.integrated;
        let selected = self.selected.filter(|_| !cell_integrated);
        let ordinary = !cell_integrated && selected.is_none() && !self.frosted;
        let desktop = ordinary && t.desktop_input_colors();
        let pointer_down = desktop && self.pointer_captured;
        let chrome_state = if !self.enabled {
            ControlChromeState::Disabled
        } else if self.captured {
            ControlChromeState::Captured
        } else if self.focus_cue {
            ControlChromeState::Focused
        } else if pointer_down {
            ControlChromeState::Pressed
        } else if desktop && self.cell_hovered {
            ControlChromeState::Hovered
        } else {
            ControlChromeState::Idle
        };

        let style = if ordinary { t.ordinary_input_chrome(chrome_state) } else { t.input_chrome(chrome_state) };
        let chrome = style.chrome;

        // One shell owns the input face and its existing disclosure compartment.
        // ComboBox keeps its semantic input-state fills as a documented
        // RecessedEditable exception.
        let input_background = self.input_background;
        let selector_face = desktop && !(self.text_input_enabled && self.captured);
        let popup_visible = self.popup_open || self.popup_reveal;
        let row_hover_face =
            cell_integrated && self.row_hovered && self.enabled && self.selected.is_none() && input_background == InputBgState::Default && !popup_visible;
        let bg_color = match input_background {
            InputBgState::Default if cell_integrated && self.text_input_enabled && chrome_state == ControlChromeState::Captured => {
                t.integrated_editor_face(true, chrome.fill.unwrap_or(t.colors.surfaces.content))
            }
            InputBgState::Default if row_hover_face => t.colors.list.row_hover,
            InputBgState::Default if pointer_down && self.enabled => t.input_chrome(ControlChromeState::Pressed).chrome.fill.unwrap(),
            InputBgState::Default | InputBgState::Browsing if selector_face => style.affordance,
            InputBgState::Default => chrome.fill.unwrap_or(t.colors.surfaces.content),
            InputBgState::Browsing => style.browsing,
            InputBgState::Custom => t.colors.combo_box_input.custom,
            InputBgState::NoMatch => t.colors.combo_box_input.no_match,
            InputBgState::Loading => t.colors.combo_box_input.loading,
        };

        let scale = cx.scale_factor;
        let one_px = cx.one_px();

        let bx = snap_to_physical(rect.x, scale);
        let by = snap_to_physical(rect.y, scale);
        let br = snap_to_physical(rect.x + rect.width, scale);
        let bb = snap_to_physical(rect.y + rect.height, scale);
        let bw = br - bx;
        let bh = bb - by;
        let snapped = RectF::new(bx, by, bw, bh);
        let radius = selected.map_or_else(
            || t.chrome_radius(ControlChromeCategory::RecessedEditable, t.geometry.combo_box.radius, false),
            |value| value.radius().min(bw.max(0.0) * 0.5).min(bh.max(0.0) * 0.5),
        );
        let physical = desktop && t.ordinary_control_focus() && t.has_input_surface_recipe(&style);
        let emphasized = matches!(chrome_state, ControlChromeState::Focused | ControlChromeState::Captured);
        let edge_thick = if physical {
            crate::widgets::text_field::graphite_input_edge(cx, bw.min(bh))
        } else if self.captured || self.focus_cue {
            (chrome.border_width * scale).round().max(1.0) / scale
        } else {
            one_px
        };

        let joined = self.joined;
        let inset = if cell_integrated {
            0.0
        } else if physical {
            edge_thick * if emphasized && joined.is_none() { 2.0 } else { 1.0 }
        } else {
            edge_thick + one_px
        };
        let surface_corners = joined.map_or(RoundedCorners::uniform(radius), |geometry| geometry.corners(snapped, radius, edge_thick));
        let surface_recipe = (!cell_integrated && selected.is_none() && joined.is_none() && !self.frosted && input_background == InputBgState::Default)
            .then(|| t.input_surface_recipe(&style))
            .flatten()
            .map(|mut recipe| {
                if desktop {
                    for stop in &mut recipe.face.stops {
                        stop.color = bg_color;
                    }
                }
                recipe
            });
        let integrated_affordance = (cell_integrated
            && chrome_state == ControlChromeState::Idle
            && !self.focused
            && !self.pointer_captured
            && !row_hover_face
            && !self.cell_hovered
            && !popup_visible
            && self.selected.is_none()
            && !self.frosted
            && input_background == InputBgState::Default)
            .then(|| t.integrated_input_affordance(&style))
            .flatten();
        // Browsing can omit the recipe while retaining the separate full-height
        // shell. Its real paint branch, rather than popup admission, owns the
        // caption's foreground layer in both the open and closed states.
        let content_layer = layer_offset + LAYER_CONTENT + 2 + 4 * u32::from(surface_recipe.is_some() || (ordinary && joined.is_none()));
        if cell_integrated {
            cx.scene.push_rect(snapped, bg_color, layer_offset + 4, None);
        } else if let Some(value) = selected {
            let prefer_hover_surface = self.hover_surface_on_closed_focus
                && self.cell_hovered
                && !popup_visible
                && chrome_state == ControlChromeState::Focused
                && self.unadorned_focus;
            let use_active_surface = matches!(chrome_state, ControlChromeState::Captured | ControlChromeState::Focused) && !prefer_hover_surface;
            let surface = value.surface_for_interaction(self.cell_hovered, use_active_surface, popup_visible);
            let border = selected_border(value, chrome_state, chrome.border_color);
            let border_layer = if self.captured || self.focus_cue {
                (layer_offset + LAYER_FOCUS) + 1
            } else {
                (layer_offset + LAYER_CONTENT) + 4
            };
            if surface.definition().stops.iter().any(|stop| stop.color.a > 0.0) {
                let (clip_rect, clip_corners) = joined
                    .and_then(|geometry| geometry.joined_surface_clip(radius, edge_thick))
                    .unwrap_or((snapped, surface_corners));
                cx.scene.begin_clip(clip_rect, Some(clip_corners));
                if matches!(input_background, InputBgState::Default | InputBgState::Browsing) {
                    cx.scene
                        .push_gradient_rect(snapped, 0.0, surface.definition(), layer_offset + LAYER_CONTENT, cx.scene_key);
                } else {
                    // A present surface retains validation/loading feedback.
                    cx.scene.push_rect(snapped, bg_color, layer_offset + LAYER_CONTENT, cx.scene_key);
                }
                cx.scene.end_clip();
            }
            if let Some(geometry) = joined {
                cx.scene.begin_clip(snapped, None);
                if value.inner_edge().a > 0.0 {
                    cx.scene.push_stroked_path(
                        geometry.outline(radius, edge_thick * 2.0 + one_px),
                        StrokeParams {
                            width: one_px.min(bh),
                            ..Default::default()
                        },
                        value.inner_edge(),
                        (layer_offset + LAYER_CONTENT) + 1,
                        None,
                    );

                    if let Some(divider) = geometry.input_divider(edge_thick, one_px) {
                        cx.scene.push_rect(divider, value.inner_edge(), (layer_offset + LAYER_CONTENT) + 1, None);
                    }
                }
                if border.a > 0.0 {
                    cx.scene.push_stroked_path(
                        geometry.outline(radius, edge_thick),
                        StrokeParams {
                            width: edge_thick.min(geometry.popup.height),
                            ..Default::default()
                        },
                        border,
                        border_layer,
                        None,
                    );
                }
                cx.scene.end_clip();
            } else {
                let inner = RectF::new(bx + edge_thick, by + edge_thick, (bw - edge_thick * 2.0).max(0.0), (bh - edge_thick * 2.0).max(0.0));
                if value.inner_edge().a > 0.0 {
                    cx.scene.push_border_rounded_rect(
                        inner,
                        value.inner_edge(),
                        one_px,
                        RoundedCorners::uniform((radius - edge_thick).max(0.0)),
                        (layer_offset + LAYER_CONTENT) + 1,
                        None,
                    );
                }
                if border.a > 0.0 {
                    cx.scene
                        .push_border_rounded_rect(snapped, border, edge_thick, RoundedCorners::uniform(radius), border_layer, None);
                }
            }
        } else if let Some(geometry) = joined {
            cx.scene.begin_clip(snapped, None);
            cx.scene
                .push_path(geometry.fill_outline(radius, edge_thick), bg_color, layer_offset + 2, cx.scene_key);
            cx.scene.push_stroked_path(
                geometry.outline(radius, edge_thick),
                StrokeParams {
                    width: edge_thick.min(geometry.popup.height),
                    ..Default::default()
                },
                chrome.border_color,
                layer_offset + 3,
                None,
            );
            if let Some(divider) = geometry.input_divider(edge_thick, one_px) {
                let neutral = t.input_chrome(ControlChromeState::Idle).chrome.border_color;
                let mut path = Path::new();
                path.move_to(divider.x, divider.y);
                path.line_to(divider.right(), divider.y);
                path.line_to(divider.right(), divider.bottom());
                path.line_to(divider.x, divider.bottom());
                path.close();
                cx.scene.push_path(path, neutral, (layer_offset + LAYER_CONTENT) + 1, None);
            }
            cx.scene.end_clip();
        } else if physical {
            let mut chrome = crate::core::theme::ControlChromeSpec {
                fill: Some(bg_color),
                ..chrome
            };
            if self.desktop_menu_layout && popup_visible && emphasized && t.ordinary_control_focus() {
                // Browsing keeps the stock focus ink inside the independent
                // Capture perimeter; neither focus nor Capture ownership moves.
                chrome.focus_color = t.control_focus_color(false);
            }
            crate::widgets::text_field::visual::paint_desktop_shell(t, cx, snapped, radius, chrome, emphasized, layer_offset);
        } else if let Some(recipe) = &surface_recipe {
            if let Some((offset, blur, color)) = t.control_contact_shadow() {
                cx.paint_drop_shadow_spread(snapped, radius, offset, 0.0, blur, color, layer_offset + LAYER_CONTENT);
            }
            cx.scene
                .push_rounded_rect(snapped, chrome.border_color, RoundedCorners::uniform(radius), layer_offset + LAYER_CONTENT + 1, None);
            if edge_thick < inset {
                let inner = RectF::new(bx + edge_thick, by + edge_thick, (bw - 2.0 * edge_thick).max(0.0), (bh - 2.0 * edge_thick).max(0.0));
                cx.scene
                    .push_gradient_rect(inner, (radius - edge_thick).max(0.0), &recipe.inner_edge, layer_offset + LAYER_CONTENT + 2, cx.scene_key);
            }
            let face = RectF::new(bx + inset, by + inset, (bw - 2.0 * inset).max(0.0), (bh - 2.0 * inset).max(0.0));
            cx.scene
                .push_gradient_rect(face, (radius - inset).max(0.0), &recipe.face, layer_offset + LAYER_CONTENT + 3, None);
        } else {
            cx.scene
                .push_rounded_rect(snapped, chrome.border_color, RoundedCorners::uniform(radius), layer_offset + 2, None);
            let inset_rect = RectF::new(bx + edge_thick, by + edge_thick, (bw - edge_thick * 2.0).max(0.0), (bh - edge_thick * 2.0).max(0.0));
            cx.scene
                .push_rounded_rect(inset_rect, style.inner_edge, RoundedCorners::uniform((radius - edge_thick).max(0.0)), layer_offset + 3, cx.scene_key);
            cx.scene.push_rounded_rect(
                RectF::new(bx + inset, by + inset, (bw - 2.0 * inset).max(0.0), (bh - 2.0 * inset).max(0.0)),
                bg_color,
                RoundedCorners::uniform((radius - inset).max(0.0)),
                layer_offset + 4,
                None,
            );
        }

        let left = snap_to_physical(rect.right() - aw, scale);
        let inner_radius = if cell_integrated { 0.0 } else { (radius - inset).max(0.0) };
        let affordance = RectF::new(left, by + inset, (br - inset - left).max(0.0), (bh - 2.0 * inset).max(0.0));
        if let Some(value) = selected {
            if value.affordance().a > 0.0 {
                let inner = RectF::new(bx + inset, by + inset, (bw - inset * 2.0).max(0.0), (bh - inset * 2.0).max(0.0));
                let corners = RoundedCorners {
                    tl: (surface_corners.tl - inset).max(0.0),
                    tr: (surface_corners.tr - inset).max(0.0),
                    bl: (surface_corners.bl - inset).max(0.0),
                    br: (surface_corners.br - inset).max(0.0),
                };
                cx.scene.begin_clip(inner, Some(corners));
                cx.scene.push_rect(affordance, value.affordance(), (layer_offset + LAYER_CONTENT) + 3, None);
                cx.scene.end_clip();
            }
        } else if let Some(gradient) = surface_recipe.as_ref().map(|recipe| &recipe.affordance).or(integrated_affordance.as_ref()) {
            cx.scene.begin_clip(affordance, None);
            let rounded_affordance = RectF::new(left - inner_radius, by + inset, affordance.width + inner_radius, (bh - 2.0 * inset).max(0.0));
            let layer = layer_offset + LAYER_CONTENT + 3 + u32::from(!cell_integrated);
            if !cell_integrated && self.enabled && self.cell_hovered {
                let pressed = self.pointer_captured;
                let fill = if pressed { t.colors.controls.background_pressed } else { t.colors.controls.background_hover };
                cx.scene
                    .push_rounded_rect(rounded_affordance, fill, RoundedCorners::uniform(inner_radius), layer, None);
            } else {
                cx.scene.push_gradient_rect(rounded_affordance, inner_radius, gradient, layer, None);
            }
            cx.scene.end_clip();
        } else {
            // Clip the supported uniform rounding to keep the joined left seam flush.
            cx.scene.begin_clip(affordance, None);
            cx.scene.push_rounded_rect(
                RectF::new(left - inner_radius, by + inset, affordance.width + inner_radius, (bh - 2.0 * inset).max(0.0)),
                if row_hover_face { t.colors.list.row_hover } else { style.affordance },
                RoundedCorners::uniform(inner_radius),
                (layer_offset + LAYER_CONTENT) + 3,
                None,
            );
            cx.scene.end_clip();
        }

        // 2. Text area.
        let leading_width = self.leading_width;
        let text_padding = self.control_text_padding;
        let mut text_rect = RectF::new(rect.x + leading_width, rect.y, (rect.width - aw - leading_width).max(0.0), rect.height);
        if let Some(definition) = self.leading_icon.and_then(|id| cx.icon_registry.get(id)) {
            let padding = text_padding;
            let size = self
                .leading_icon_size
                .map_or(t.typography.input_font_size, |_| (leading_width - padding).max(0.0))
                .min((rect.height - self.leading_inset_y * 2.0).max(0.0))
                .min((rect.width - aw - padding * 2.0).max(0.0));
            if size > 0.0 {
                let centered_top = (rect.height - size) * 0.5;
                let clearance = centered_top.max(0.0);
                let offset = self.leading_icon_y_offset.clamp(-clearance, clearance);
                let definition = cx.icon_registry.presentation(definition, size);
                cx.scene.push_icon(
                    definition,
                    snap_to_physical(rect.x + padding, scale),
                    snap_to_physical(rect.y + centered_top + offset, scale),
                    size,
                    chrome.content_color,
                    content_layer,
                );
            }
        }
        let marks = if !cell_integrated && !self.frosted { self.marks } else { None };
        if let Some((presentation, measured, slots)) = marks {
            let padding = text_padding;
            let content = RectF::new(text_rect.x + padding, text_rect.y, (text_rect.width - 2.0 * padding).max(0.0), text_rect.height);
            measured.paint(cx, presentation, content, slots, chrome.content_color, content_layer);
            text_rect = slots.label_rect(text_rect);
        }
        if !self.text_input_enabled {
            let padding_x = text_padding;
            let text_viewport = RectF::new(text_rect.x + padding_x, text_rect.y, (text_rect.width - padding_x * 2.0).max(0.0), text_rect.height);
            cx.scene.begin_clip(text_viewport, None);
            let value = self.text;
            if !value.is_empty() {
                let run = t.ui_body(t.typography.font_size).shape(cx.text_engine, value);
                let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, run.ascent, run.descent, t.typography.baseline_offset);
                let text_y = baseline_y - run.ascent;
                cx.text_engine
                    .draw(&run, text_viewport.x, text_y, chrome.content_color, content_layer, cx.scene);
            }
            cx.scene.end_clip();
        }

        // 2b. Ghost completion (visual only — muted suffix after typed text, not part of value)
        if self.popup_open {
            if let Some(ghost) = self.ghost_completion {
                let font_size = if self.text_input_enabled { t.typography.input_font_size } else { t.typography.font_size };
                let font = t.ui_body(font_size);
                let input_run = font.shape(cx.text_engine, self.text);
                let ghost_run = font.shape(cx.text_engine, ghost);
                let ghost_x = text_rect.x + text_padding + input_run.width;
                let ghost_y = rect.y + (rect.height - ghost_run.height) / 2.0;
                if marks.is_some() {
                    cx.scene.begin_clip(
                        RectF::new(text_rect.x + text_padding, text_rect.y, (text_rect.width - text_padding * 2.0).max(0.0), text_rect.height),
                        None,
                    );
                }
                cx.scene
                    .push_text_with_backgrounds(&ghost_run, ghost_x, ghost_y, t.colors.typography.muted, vec![], content_layer, None);
                if marks.is_some() {
                    cx.scene.end_clip();
                }
            }
        }

        // 3. Subtle separator between text area and affordance
        if self.desktop_menu_layout {
            cx.scene.begin_clip(rect, None);
        }
        // SPEC-HAL-093 v3: 1-physical-pixel thickness, snapped to physical pixel grid.
        //
        // Details remain above the face and its compartment across pipelines.
        let affordance_layer = (layer_offset + LAYER_CONTENT) + 4 + 2 * u32::from(surface_recipe.is_some());
        let sep_x = snap_to_physical(rect.x + rect.width - aw, scale);

        // Keep the divider inside the editable body. When focused/captured,
        // the outer shell thickens; a full-height separator would cut through
        // that focus edge and make the control look unfinished.
        let sep_inset = edge_thick + 2.0 * one_px;
        let sep_top = by + sep_inset;
        let sep_bottom = bb - sep_inset;
        let separator = if physical {
            t.desktop_separator()
        } else {
            selected.map_or(style.inner_edge, InputSurfaceAppearance::inner_edge)
        };
        if selected.is_none() || separator.a > 0.0 {
            cx.scene.push_rounded_rect(
                RectF::new(sep_x, sep_top, one_px, (sep_bottom - sep_top).max(0.0)),
                separator,
                RoundedCorners::uniform(0.5),
                affordance_layer,
                None,
            );
        }

        // 4. Chevron centered in the existing affordance.
        let aff_rect = RectF {
            x:      rect.x + rect.width - aw,
            y:      rect.y,
            width:  aw,
            height: rect.height,
        };
        let center_x = aff_rect.x + aff_rect.width * 0.5;
        let center_y = aff_rect.y + aff_rect.height * 0.5;
        let direction = if self.popup_open { -1.0 } else { 1.0 };

        // An explicitly absent perimeter uses the existing caret as the one
        // current-owner cue. It never clears or mirrors framework authority.
        let borderless_cue = !cell_integrated
            && selected.is_some_and(|value| value.focus_colors().is_some() && selected_border(value, chrome_state, chrome.border_color).a == 0.0);
        let indicator_width = if borderless_cue {
            match chrome_state {
                ControlChromeState::Focused => 1.875,
                ControlChromeState::Captured => 2.5,
                _ => 1.25,
            }
        } else {
            1.25
        };
        let stroke = StrokeParams {
            width: indicator_width,
            ..Default::default()
        };
        let default_extents = Size::new(3.0, 1.5);
        let extents = self.chevron_half_extents.map_or(default_extents, |requested| {
            // Butt caps extend at most half a stroke horizontally. Only
            // the vertical tip can extend as far as the miter limit.
            let half_width = center_x - aff_rect.x.max(rect.x) - stroke.width * 0.5;
            let half_height = aff_rect.height * 0.5 - stroke.width * stroke.miter_limit;
            if half_width > 0.0 && half_height > 0.0 {
                Size::new(requested.width.min(half_width), requested.height.min(half_height))
            } else {
                default_extents
            }
        });
        let tip = direction * extents.height;
        let mut arrow = Path::new();
        arrow.move_to(center_x - extents.width, center_y - tip);
        arrow.line_to(center_x, center_y + tip);
        arrow.line_to(center_x + extents.width, center_y - tip);
        cx.scene.push_stroked_path(arrow, stroke, chrome.content_color, affordance_layer, None);

        if self.desktop_menu_layout {
            cx.scene.end_clip();
        }

        // The selected perimeter or caret above is the complete owner cue.
    }
}
