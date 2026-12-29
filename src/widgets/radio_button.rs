//! Radio member presentation from SPEC-HAL-130 group state.
//!
//! SPEC-HAL-208 label ownership stays within this widget. Semantic snapshots are
//! supplied by the group; this widget retains its own label and hover animation.

use crate::{
    core::{
        animation::{Animation, AnimationSample, Easing, TransitionHandle},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{LAYER_CONTENT, RoundedCorners},
        style::{BorderStyle, DecorationStack, DecorationState},
        text_engine::compute_control_text_baseline_y,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    utils::id::WidgetInternalId,
    widgets::{
        checkbox::paint_binary_indicator,
        radio_group::{RadioGroupState, RadioId},
    },
};

// ============================================================================
// Projected State (SPEC-HAL-130)
// ============================================================================

/// Snapshot of one member's semantic presentation from [`RadioGroupState`].
///
/// This is an ordinary value, not a live binding or an independent selection owner.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioButtonState {
    /// Whether the group's selected value equals this member's ID.
    pub checked: bool,

    /// Whether the group's internal focused member equals this member's ID.
    pub focused: bool,

    /// Whether the group's transient active member equals this member's ID.
    pub active: bool,

    /// Whether the supplied group is disabled.
    pub disabled: bool,
}

// ============================================================================
// RadioButton Widget (SPEC-HAL-130 + SPEC-HAL-208)
// ============================================================================

/// Radio member indicator with an optional owned label and retained hover presentation.
///
/// Checked, focused, active and disabled values come from the supplied
/// [`RadioGroupState`]; this widget owns no selection. It does retain its member
/// ID, optional label, hover values and animation handles. Labels are painted
/// directly under SPEC-HAL-208 rather than represented by child widgets.
///
/// [`Self::paint_with_group`] uses an explicit group snapshot. Ordinary [`Widget`]
/// painting has no group argument and uses the existing enabled, unchecked,
/// unfocused and inactive fallback; it does not provide automatic selection.
/// The default is an indicator-only member with value `RadioId(0)`.
pub struct RadioButton {
    /// Per-widget identity, separate from the caller-supplied member value.
    internal_id: WidgetInternalId,

    /// Member value used when projecting the supplied group state.
    id: RadioId,

    /// Owned label under SPEC-HAL-208 INV-A1; `None` means indicator-only.
    label: Option<String>,

    /// Current sampled hover interpolation used by the painter.
    hover_t: f32,

    /// Requested hover endpoint for the current presentation transition.
    hover_target: f32,

    /// Current hover transition owned by the existing Timeline.
    hover_anim: Option<TransitionHandle>,

    /// Previous transition awaiting cancellation or release at ordinary Update.
    hover_retiring: Option<TransitionHandle>,
}

impl RadioButton {
    /// Create an indicator-only member with fresh widget identity and zero hover.
    ///
    /// The supplied ID is stored without membership validation or group binding.
    pub fn new(id: RadioId) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: None,
            hover_t: 0.0,
            hover_target: 0.0,
            hover_anim: None,
            hover_retiring: None,
        }
    }

    /// Create a member with fresh widget identity and an owned integrated label.
    ///
    /// The supplied text is retained even when empty, unlike the absent label in
    /// [`Self::new`]. Construction does not bind or select the member in a group.
    pub fn with_label(id: RadioId, label: impl Into<String>) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: Some(label.into()),
            hover_t: 0.0,
            hover_target: 0.0,
            hover_anim: None,
            hover_retiring: None,
        }
    }

    /// Return the stored caller-supplied member value.
    pub fn radio_id(&self) -> RadioId {
        self.id
    }

    /// Borrow the stored label, distinguishing `None` from a present empty string.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Derive an ordinary semantic snapshot from the supplied group state.
    ///
    /// Selected, focused and active values compare the corresponding group field
    /// with this member's ID; disabled copies the group flag. No state is mutated,
    /// membership checked or future change subscribed to.
    pub fn project(&self, group: &RadioGroupState) -> RadioButtonState {
        project_radio_button(self.id, group)
    }

    /// Paint the supplied group's current semantic snapshot and stored presentation.
    ///
    /// Uses the owned label and hover interpolation without mutating group state.
    /// Framework focus/capture cue qualification remains with the paint context.
    pub fn paint_with_group(&self, cx: &mut PaintContext, rect: RectF, group: &RadioGroupState) {
        let state = self.project(group);
        self.paint_projected(cx, rect, &state);
    }

    /// Emit primitives from the supplied snapshot, owned label and current hover.
    fn paint_projected(&self, cx: &mut PaintContext, rect: RectF, state: &RadioButtonState) {
        paint_radio_button(cx, rect, self.label(), state, self.hover_t, 0.0);
    }

    fn animate_hover(&mut self, cx: &mut EventContext, target: f32, easing: Easing) {
        self.hover_target = target;

        if cx.has_animation() {
            for handle in [self.hover_retiring.take(), self.hover_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }

            self.hover_anim = cx.start_animation(Animation {
                from: self.hover_t,
                to: target,
                duration: 0.08,
                easing,
            });
        } else if let Some(handle) = self.hover_anim.take() {
            self.hover_retiring = Some(handle);
        }

        if self.hover_anim.is_none() && self.hover_t != target {
            self.hover_t = target;
            cx.invalidate_paint();
        }
    }
}

pub(crate) fn project_radio_button(id: RadioId, group: &RadioGroupState) -> RadioButtonState {
    RadioButtonState {
        checked:  group.selected == Some(id),
        focused:  group.focused == Some(id),
        active:   group.active == Some(id),
        disabled: group.disabled,
    }
}

pub(crate) fn paint_radio_button(cx: &mut PaintContext, rect: RectF, label: Option<&str>, state: &RadioButtonState, hover_t: f32, _focus_t: f32) {
    let theme = cx.theme;
    let geom = &theme.geometry.checkbox; // Reuse checkbox geometry for radio

    // Radio circle is square-bounded, centered vertically in rect
    let circle_size = geom.size;
    let circle_y = rect.y + (rect.height - circle_size) / 2.0;
    let circle_rect = RectF::new(rect.x, circle_y, circle_size, circle_size);

    let focused = !state.disabled && state.focused && cx.has_focus_cue();

    // Pressed tint remains independent of the framework's focus-cue eligibility.
    let (bg_color, border_color) = if state.disabled {
        (theme.colors.surfaces.content, theme.colors.borders.default)
    } else if state.active || focused {
        (theme.colors.surfaces.content, theme.colors.borders.focus)
    } else {
        let hover_border = theme.colors.borders.default.lerp(theme.colors.borders.focus, hover_t);
        (theme.colors.surfaces.content, hover_border)
    };

    // Circular radius = half the size
    let outer_radius = circle_size * geom.checkmark_leg_ratio;
    let border_thickness = geom.border_thickness;

    let mechanical = theme.ordinary_radio();
    let stock_focus = mechanical && theme.ordinary_control_focus();

    if mechanical {
        let hover = if state.disabled { 0.0 } else { hover_t };
        let pressed = if state.active { 1.0 } else { 0.0 };
        let checked = if state.checked { 1.0 } else { 0.0 };
        let mut recipe = theme.checkbox_recipe(checked, hover, pressed, state.disabled);
        if !state.disabled && focused && !stock_focus {
            recipe.edge = if state.active || (focused && !stock_focus) {
                theme.colors.borders.focus
            } else {
                recipe.edge.lerp(theme.colors.borders.focus, hover)
            };
        }

        if let Some((offset, blur, color)) = theme.control_contact_shadow() {
            cx.paint_drop_shadow_spread(circle_rect, outer_radius, offset, 0.0, blur, color, LAYER_CONTENT);
        }
        paint_binary_indicator(cx, circle_rect, outer_radius, &recipe, LAYER_CONTENT + 1);
        if stock_focus && focused && !cx.has_capture() {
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
    if state.checked {
        let dot_color = if state.disabled { theme.colors.typography.muted } else { theme.colors.accents.primary };

        let inset = geom.checkmark_inset;
        let dot_size = circle_size - inset - inset;
        let dot_rect = RectF::new(circle_rect.x + inset, circle_rect.y + inset, dot_size, dot_size);
        let dot_radius = dot_size * geom.checkmark_leg_ratio;

        if mechanical {
            let dot = theme.radio_dot(state.disabled);
            cx.scene.push_gradient_rect(dot_rect, dot_radius, &dot, LAYER_CONTENT + 4, None);
        } else {
            cx.scene
                .push_rounded_rect(dot_rect, dot_color, RoundedCorners::uniform(dot_radius), LAYER_CONTENT + 2, None);
        }
    }

    // SPEC-HAL-208 INV-C1: Paint label text after indicator
    if let Some(label_text) = label {
        let font_size = theme.typography.font_size;
        let font = theme.ui_body(font_size);
        let run = font.shape(cx.text_engine, label_text);

        let label_x = rect.x + circle_size + geom.label_gap;

        // SPEC-HAL-092/208 INV-B3: Baseline-aligned label text
        let metrics = font.run_metrics(cx.text_engine, &run, None).expect("radio caption metrics");
        let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
        let label_y = baseline_y - metrics.ascent;

        let text_color = theme.field_caption_color(state.disabled);
        cx.text_engine.draw(&run, label_x, label_y, text_color, LAYER_CONTENT + 2, cx.scene);
    }
}

impl Default for RadioButton {
    fn default() -> Self {
        Self::new(RadioId(0))
    }
}

impl WidgetDowncast for RadioButton {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for RadioButton {
    fn theme_change_requires_layout(&self, previous: &crate::core::theme::Theme, next: &crate::core::theme::Theme) -> bool {
        !previous.same_control_metrics(next)
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Height = control_height for consistent alignment with TextField/SpinBox/etc.
        let width = constraints.max_width;
        let height = cx.theme.geometry.text_field.height;
        let height = height.clamp(constraints.min_height, constraints.max_height);

        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Default paint without group state — paint as unchecked, unfocused, inactive, enabled
        let default_state = RadioButtonState {
            checked:  false,
            focused:  false,
            active:   false,
            disabled: false,
        };

        self.paint_projected(cx, rect, &default_state);
    }

    fn id(&self) -> WidgetInternalId {
        self.internal_id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.animate_hover(cx, 1.0, Easing::EaseOut);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.animate_hover(cx, 0.0, Easing::EaseIn);
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if let Some(handle) = self.hover_retiring {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::TypeMismatch) => {
                    panic!("RadioButton presentation handle must contain f32");
                }
                Some(_) => {
                    cx.cancel_animation(handle);
                    self.hover_retiring = None;
                }
                None => {}
            }
        }

        let Some(handle) = self.hover_anim else {
            return;
        };

        let value = match cx.sample_animation::<f32>(handle) {
            Some(AnimationSample::Active(value)) => value,
            Some(AnimationSample::Completed(value)) => {
                self.hover_anim = None;
                value
            }
            Some(AnimationSample::Cancelled) => {
                self.hover_anim = None;
                self.hover_t
            }
            Some(AnimationSample::Missing) => {
                self.hover_anim = None;
                self.hover_target
            }
            None => {
                self.hover_anim = None;
                self.hover_retiring = Some(handle);
                self.hover_target
            }
            Some(AnimationSample::TypeMismatch) => {
                panic!("RadioButton presentation handle must contain f32");
            }
        };

        if self.hover_t != value {
            self.hover_t = value;
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.hover_anim.is_some() || self.hover_retiring.is_some()
    }

    fn on_mount(&mut self) {
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
    }

    fn on_unmount(&mut self) {
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
    }

    fn debug_type_name(&self) -> &'static str {
        "RadioButton"
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        core::{
            animation::{AnimationContext, Timeline},
            event::KeyboardAuthorityMode,
            icon::IconRegistry,
            rect_authority::{PaintAuthorityGuard, UpdateAuthorityGuard},
            scene::{SceneBuilder, SceneNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        utils::id::TreeWidgetId,
    };

    pub(crate) fn radio_event(timeline: Option<&mut Timeline>) -> EventContext<'_> {
        EventContext::new(
            TreeWidgetId::from_raw(7),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            None,
            timeline.map(AnimationContext::new),
            false,
            false,
            KeyboardAuthorityMode::Navigation,
        )
    }

    pub(crate) fn radio_paint(timeline: &Timeline, theme: &Theme, paint: impl FnOnce(&mut PaintContext)) -> Vec<SceneNode> {
        let tree = WidgetTree::new();
        let mut scene = SceneBuilder::new();
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let mut hits = Vec::new();
        let mut tooltips = Vec::new();
        let rects = Default::default();
        {
            let mut cx = PaintContext::new(
                &tree,
                &mut scene,
                theme,
                &mut text,
                &icons,
                0,
                timeline,
                &rects,
                &mut hits,
                &mut tooltips,
                1.0,
                None,
                KeyboardAuthorityMode::Navigation,
            );
            let _paint = PaintAuthorityGuard::enter();
            paint(&mut cx);
        }
        assert!(hits.is_empty() && tooltips.is_empty());
        scene.build().root
    }

    fn update(button: &mut RadioButton, timeline: Option<&mut Timeline>) -> (bool, bool, bool) {
        let _update = UpdateAuthorityGuard::enter();
        let mut cx = UpdateContext::new(timeline.map(AnimationContext::new));
        button.update(0.0, &mut cx);
        cx.take_widget_invalidations()
    }

    #[test]
    fn radio_hover_update_publishes_samples_and_paint_is_read_only() {
        let mut button = RadioButton::with_label(RadioId(1), "Choice");
        let mut timeline = Timeline::new();
        timeline.update(0.0).unwrap();
        button.on_hover_enter(&mut radio_event(Some(&mut timeline)));
        let handle = button.hover_anim.unwrap();
        assert!(button.needs_update());
        assert_eq!(timeline.sample::<f32>(handle), AnimationSample::Active(0.0));
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
        assert_eq!(button.hover_t, 0.0);

        timeline.update(0.04).unwrap();
        let AnimationSample::Active(value) = timeline.sample::<f32>(handle) else {
            panic!()
        };
        assert!(value > 0.0 && value < 1.0);
        assert_eq!(update(&mut button, Some(&mut timeline)), (true, false, false));
        assert_eq!(button.hover_t, value);
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));

        timeline.update(0.06).unwrap();
        let theme = Theme::default();
        let identity = button.id();
        for _ in 0..2 {
            radio_paint(&timeline, &theme, |cx| {
                button.paint(cx, RectF::new(0.0, 0.0, 100.0, 24.0), &[]);
                button.paint_with_group(cx, RectF::new(0.0, 30.0, 100.0, 24.0), &RadioGroupState::default());
            });
            assert_eq!(button.hover_t, value);
            assert_eq!(button.hover_anim, Some(handle));
            assert_eq!(button.id(), identity);
        }

        button.on_hover_leave(&mut radio_event(Some(&mut timeline)));
        let replacement = button.hover_anim.unwrap();
        assert_eq!(timeline.sample::<f32>(handle), AnimationSample::Cancelled);
        assert_ne!(replacement, handle);
        assert_eq!(timeline.sample::<f32>(replacement), AnimationSample::Active(value));
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
        timeline.update(0.15).unwrap();
        assert_eq!(timeline.sample::<f32>(replacement), AnimationSample::Completed(0.0));
        assert_eq!(update(&mut button, Some(&mut timeline)), (true, false, false));
        assert_eq!(button.hover_t, 0.0);
        assert!(!button.needs_update());
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
    }

    #[test]
    fn radio_hover_cancel_missing_and_unavailable_capability_settle_explicitly() {
        let mut button = RadioButton::new(RadioId(1));
        let mut timeline = Timeline::new();
        timeline.update(0.0).unwrap();
        button.on_hover_enter(&mut radio_event(Some(&mut timeline)));
        timeline.update(0.04).unwrap();
        update(&mut button, Some(&mut timeline));
        let value = button.hover_t;
        timeline.cancel(button.hover_anim.unwrap());
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
        assert_eq!(button.hover_t, value);
        assert!(!button.needs_update());

        button.on_hover_enter(&mut radio_event(Some(&mut timeline)));
        let missed = button.hover_anim.unwrap();
        timeline.update(0.13).unwrap();
        timeline.update(0.14).unwrap();
        assert_eq!(timeline.sample::<f32>(missed), AnimationSample::Missing);
        assert_eq!(update(&mut button, Some(&mut timeline)), (true, false, false));
        assert_eq!(button.hover_t, 1.0);
        assert!(!button.needs_update());

        button.on_hover_leave(&mut radio_event(Some(&mut timeline)));
        let unavailable = button.hover_anim.unwrap();
        assert_eq!(timeline.sample::<f32>(unavailable), AnimationSample::Active(1.0));
        assert_eq!(update(&mut button, None), (true, false, false));
        assert_eq!(button.hover_t, 0.0);
        assert_eq!(timeline.sample::<f32>(unavailable), AnimationSample::Active(1.0));
        assert!(button.needs_update(), "unavailable Update must retain custody while the admitted Timeline ID is still Active");
        assert_eq!(update(&mut button, None), (false, false, false));
        assert!(button.needs_update());
        assert_eq!(button.hover_t, 0.0);
        assert_eq!(timeline.sample::<f32>(unavailable), AnimationSample::Active(1.0));
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
        assert_eq!(timeline.sample::<f32>(unavailable), AnimationSample::Cancelled);
        assert!(!button.needs_update());

        button.on_hover_enter(&mut radio_event(None));
        assert_eq!(button.hover_t, 1.0);
        assert!(!button.needs_update());

        button.on_hover_leave(&mut radio_event(Some(&mut timeline)));
        let event_retiring = button.hover_anim.unwrap();
        button.on_hover_enter(&mut radio_event(None));
        assert_eq!(button.hover_t, 1.0);
        assert!(button.hover_anim.is_none());
        assert!(button.needs_update());
        button.on_hover_leave(&mut radio_event(None));
        assert_eq!(button.hover_t, 0.0);
        button.on_hover_enter(&mut radio_event(None));
        assert_eq!(button.hover_t, 1.0);
        assert_eq!(update(&mut button, None), (false, false, false));
        assert_eq!(timeline.sample::<f32>(event_retiring), AnimationSample::Active(1.0));
        assert!(button.needs_update());
        button.on_hover_leave(&mut radio_event(Some(&mut timeline)));
        let replacement = button.hover_anim.unwrap();
        assert_ne!(replacement, event_retiring);
        assert_eq!(timeline.sample::<f32>(event_retiring), AnimationSample::Cancelled);
        assert_eq!(timeline.sample::<f32>(replacement), AnimationSample::Active(1.0));
        assert_eq!(update(&mut button, None), (true, false, false));
        assert_eq!(button.hover_t, 0.0);
        assert!(button.needs_update());
        assert_eq!(timeline.sample::<f32>(replacement), AnimationSample::Active(1.0));
        assert_eq!(update(&mut button, Some(&mut timeline)), (false, false, false));
        assert_eq!(timeline.sample::<f32>(replacement), AnimationSample::Cancelled);
        assert!(!button.needs_update());
        button.on_unmount();
        assert_eq!((button.hover_t, button.hover_target, button.hover_anim), (0.0, 0.0, None));
        button.on_mount();
        assert!(!button.needs_update());
    }

    #[test]
    fn radio_projection_preserves_indicator_label_dot_and_focus_primitives() {
        let mut theme = Theme::dark();
        theme.colors.controls.background = theme.colors.controls.background.lighten(0.1);
        let stock_palettes = [Theme::light(), Theme::dark()];
        let timeline = Timeline::new();
        let rect = RectF::new(10.0, 20.0, 160.0, 24.0);
        let id = RadioId(9);
        let states = [
            (None, false, false, false),
            (Some("Choice"), true, false, false),
            (Some("Choice"), false, true, false),
            (Some(""), true, true, false),
            (Some("Disabled"), true, false, true),
        ];
        for (label, checked, focused, disabled) in states {
            let button = match label {
                Some(label) => RadioButton::with_label(id, label),
                None => RadioButton::new(id),
            };
            let group = RadioGroupState {
                selected: checked.then_some(id),
                disabled,
                focused: focused.then_some(id),
                active: None,
            };
            assert_eq!(button.project(&group), project_radio_button(id, &group));
            let snapshot = group.clone();
            let nodes = radio_paint(&timeline, &theme, |cx| button.paint_with_group(cx, rect, &group));
            assert_eq!(group, snapshot);
            assert_eq!(button.label(), label);
            let size = theme.geometry.checkbox.size;
            let circle = RectF::new(rect.x, rect.y + (rect.height - size) / 2.0, size, size);
            for stock in &stock_palettes {
                let stock_nodes = radio_paint(&timeline, stock, |cx| button.paint_with_group(cx, rect, &group));
                let edge_color = match (stock.is_dark(), disabled) {
                    (true, true) => 0x36383a,
                    (true, false) => 0x7a7e82,
                    (false, _) => 0x96989b,
                };
                let size = stock.geometry.checkbox.size;
                let circle = RectF::new(rect.x, rect.y + (rect.height - size) / 2.0, size, size);
                let radius = size * stock.geometry.checkbox.checkmark_leg_ratio;
                assert!(stock_nodes.iter().any(|node| matches!(node, SceneNode::RoundedRect(edge)
                    if edge.rect == circle && edge.radius == radius
                        && edge.color == crate::core::paint::Color::from_hex(edge_color).into())));
                let inset = stock.geometry.checkbox.checkmark_inset;
                let dots = stock_nodes
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::GradientRect(dot) if dot.z_index == LAYER_CONTENT + 4 => Some(dot),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(dots.len(), usize::from(checked));
                if let Some(dot) = dots.first() {
                    assert_eq!(dot.rect, RectF::new(circle.x + inset, circle.y + inset, size - 2.0 * inset, size - 2.0 * inset));
                    assert_eq!(
                        dot.gradient.stops[1].color,
                        if disabled {
                            stock.colors.typography.muted
                        } else {
                            crate::core::paint::Color::from_hex(if stock.is_dark() { 0x151617 } else { 0x2787cd })
                        }
                    );
                }
                assert!(!stock_nodes.iter().any(|node| matches!(node, SceneNode::BorderRect(_))));
            }
            let SceneNode::RoundedRect(border) = &nodes[0] else { panic!() };
            assert_eq!(border.rect, circle);
            assert_eq!(border.z_index, 2);
            assert_eq!(border.color, theme.colors.borders.default.into());
            assert_eq!(border.radius, size * theme.geometry.checkbox.checkmark_leg_ratio);
            let SceneNode::RoundedRect(fill) = &nodes[1] else { panic!() };
            assert_eq!(fill.z_index, 2);
            let thickness = theme.geometry.checkbox.border_thickness;
            assert_eq!(
                fill.rect,
                RectF::new(circle.x + thickness, circle.y + thickness, (size - 2.0 * thickness).max(0.0), (size - 2.0 * thickness).max(0.0),)
            );
            assert_eq!(fill.color, theme.colors.surfaces.content.into());
            let dots: Vec<_> = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::RoundedRect(dot) if dot.z_index == 4 => Some(dot),
                    _ => None,
                })
                .collect();
            assert_eq!(dots.len(), usize::from(checked));
            if let Some(dot) = dots.first() {
                let inset = theme.geometry.checkbox.checkmark_inset;
                assert_eq!(dot.rect, RectF::new(circle.x + inset, circle.y + inset, size - 2.0 * inset, size - 2.0 * inset));
                assert_eq!(dot.color, if disabled { theme.colors.typography.muted } else { theme.colors.accents.primary }.into());
            }
            let focus: Vec<_> = nodes
                .iter()
                .filter_map(|node| match node {
                    SceneNode::BorderRect(border) if border.z_index == crate::core::paint::LAYER_FOCUS => Some(border),
                    _ => None,
                })
                .collect();
            assert!(focus.is_empty(), "projected member focus requires a current framework owner");
            if let Some(label) = label.filter(|label| !label.is_empty()) {
                let text = nodes
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Text(text) => Some(text),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(text.text, label);
                assert_eq!(text.position.x, rect.x + size + theme.geometry.checkbox.label_gap);
                assert_eq!(text.z_index, LAYER_CONTENT + 2);
            } else if label.is_none() {
                assert!(!nodes.iter().any(|node| matches!(node, SceneNode::Text(_))));
            }
        }
    }
}
