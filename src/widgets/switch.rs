//! Binary Switch semantics with owned labels and retained track/thumb presentation.
//!
//! SPEC-HAL-209 owns state and emission; SPEC-HAL-208/208A own label placement.
//! Appearance and Timeline samples do not own the binary value or input authority.

use crate::{
    core::{
        animation::{Animation, AnimationSample, Easing, TransitionHandle},
        appearance::SwitchAppearance,
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind, PointerType},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{LAYER_CONTENT, RoundedCorners},
        text_engine::compute_control_text_baseline_y,
        theme::SliderTrackRecipe,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::form_binder::{BindingKey, ChangeWriter},
    utils::id::WidgetInternalId,
    widgets::slider::paint_track_thumb_with_edge,
};

// ============================================================================
// State & Events (SPEC-HAL-209 INV-A1: Binary State Only)
// ============================================================================

/// Writable semantic values for one Switch, with Checkbox's binary-state semantics.
///
/// The default is OFF, enabled, unfocused and inactive. Focus and active are local
/// mirrors, not framework domain focus/capture. External values are not validated
/// or normalized by this data type.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchState {
    /// Persistent ON/OFF value, independent of animation progress and focus.
    pub on: bool,

    /// Interaction override; actual widget disable clears local focus and active state.
    pub disabled: bool,

    /// Local focus mirror, not authoritative framework FocusManager state.
    pub focused: bool,

    /// Transient active press, independent of the committed ON/OFF value.
    pub active: bool,
}

impl Default for SwitchState {
    fn default() -> Self {
        Self {
            on:       false,
            disabled: false,
            focused:  false,
            active:   false,
        }
    }
}

/// Closed Switch semantic events, sharing Checkbox's value and transient rules.
///
/// Every variant is ignored without mutation when the supplied state is disabled.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SwitchEvent {
    /// Toggle ON/OFF and clear active state while preserving local focus.
    Activate,

    /// Clear active state without changing the value or local focus.
    Cancel,

    /// Set local focus without changing the value or active state.
    FocusGain,

    /// Clear local focus and active state without changing the value.
    FocusLoss,
}

/// Apply one semantic event synchronously to the borrowed Switch state.
///
/// Enabled `Activate` toggles `on` and returns `Some(new_on)`. `None` may still
/// accompany transient changes. Disabled state ignores every event, including
/// externally inconsistent focus/active values, without normalization. No raw
/// input, callback, binding, appearance or scheduling owner is added here.
pub fn reduce_switch(state: &mut SwitchState, event: SwitchEvent) -> Option<bool> {
    // SPEC-HAL-209 INV-E1: Disabled is absolute
    if state.disabled {
        return None;
    }

    match event {
        SwitchEvent::Activate => {
            state.on = !state.on;
            state.active = false;
            Some(state.on)
        }
        SwitchEvent::Cancel => {
            state.active = false;
            None
        }
        SwitchEvent::FocusGain => {
            state.focused = true;
            None
        }
        SwitchEvent::FocusLoss => {
            state.focused = false;
            state.active = false;
            None
        }
    }
}

// ============================================================================
// Widget (SPEC-HAL-209 + SPEC-HAL-208)
// ============================================================================

/// Horizontal owned-label placement in LTR flow order under SPEC-HAL-208A.
///
/// Defaults to [`Self::Trailing`]. No automatic RTL remapping is performed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LabelSide {
    /// Label before the indicator in flow order (left in LTR).
    Leading,

    /// Label after the indicator in flow order (right in LTR). Default.
    #[default]
    Trailing,
}

/// Binary Switch with a moving track/thumb presentation and optional owned label.
///
/// SPEC-HAL-209 semantic events reduce first, then synchronously publish a value
/// delta through the callback and optional FormBinder binding. Admitted direct
/// primary Down, qualified Touch Tap and framework keyboard activation retain
/// their existing input owners. Timeline progress changes presentation only.
///
/// The default is OFF and enabled, with fresh widget identity, no local focus or
/// active press, no label, trailing label side and no instance appearance. The
/// label is owned and painted by this control, not a child or sibling widget.
/// Ordinary Theme presentation and explicit checked [`SwitchAppearance`] retain
/// their distinct paint and framework-qualified focus adapters.
pub struct Switch {
    /// Fresh per-widget identity, independent of the ON/OFF value.
    id: WidgetInternalId,

    /// Persistent value and local interaction mirrors.
    state: SwitchState,

    /// Optional checked construction-time palette for the authored rounded recipe.
    appearance: Option<SwitchAppearance>,

    /// Owned label under SPEC-HAL-208 INV-A3; `None` is track-only.
    label: Option<String>,

    /// SPEC-HAL-208A INV-H1: which side of the track the label occupies.
    label_side: LabelSide,

    /// Synchronous semantic toggle callback, invoked before optional binding output.
    on_toggle_changed: Option<Box<dyn FnMut(bool)>>,

    /// Interned binding key and existing writer for bool value deltas.
    binding: Option<(BindingKey, ChangeWriter)>,

    /// Layout-computed bounds for hit-testing.
    layout_bounds: Size,

    /// Natural indicator, gap and owned-label span, before allocation clipping.
    cached_content_width: f32,

    /// Enabled-state presentation change awaiting ordinary Update paint invalidation.
    paint_dirty: bool,

    /// Published hover interpolation consumed by the painter.
    hover_t: f32,

    /// Requested endpoint of the hover presentation.
    hover_target: f32,

    /// Current Timeline-owned hover playback.
    hover_anim: Option<TransitionHandle>,

    /// Displaced hover playback retained until cancellation becomes available.
    hover_retiring: Option<TransitionHandle>,

    /// Published thumb-travel interpolation, never the semantic ON/OFF value.
    toggle_t: f32,

    /// Requested presentation endpoint for the current binary value.
    toggle_target: f32,

    /// Current Timeline-owned thumb-travel playback.
    toggle_anim: Option<TransitionHandle>,

    /// Displaced toggle playback retained until cancellation becomes available.
    toggle_retiring: Option<TransitionHandle>,
}

impl Switch {
    /// Create an OFF, enabled Switch with fresh widget identity and settled presentation.
    ///
    /// Uses [`SwitchState::default`], no label, trailing side, no instance
    /// appearance, callback, binding or playback. [`Self::default`] uses this path.
    pub fn new() -> Self {
        Self {
            id:                   WidgetInternalId::new(),
            state:                SwitchState::default(),
            appearance:           None,
            label:                None,
            label_side:           LabelSide::default(),
            on_toggle_changed:    None,
            binding:              None,
            layout_bounds:        Size::zero(),
            cached_content_width: 0.0,
            paint_dirty:          false,
            hover_t:              0.0,
            hover_target:         0.0,
            hover_anim:           None,
            hover_retiring:       None,
            toggle_t:             0.0,
            toggle_target:        0.0,
            toggle_anim:          None,
            toggle_retiring:      None,
        }
    }

    /// Create a Switch with the supplied initial ON/OFF value and matching visual endpoint.
    ///
    /// Widget identity is fresh; it is enabled, locally unfocused/inactive, with
    /// no label, trailing side and no instance appearance, callback or binding.
    pub fn on(on: bool) -> Self {
        Self {
            id:                   WidgetInternalId::new(),
            state:                SwitchState { on, ..Default::default() },
            appearance:           None,
            label:                None,
            label_side:           LabelSide::default(),
            on_toggle_changed:    None,
            binding:              None,
            layout_bounds:        Size::zero(),
            cached_content_width: 0.0,
            paint_dirty:          false,
            hover_t:              0.0,
            hover_target:         0.0,
            hover_anim:           None,
            hover_retiring:       None,
            toggle_t:             if on { 1.0 } else { 0.0 },
            toggle_target:        if on { 1.0 } else { 0.0 },
            toggle_anim:          None,
            toggle_retiring:      None,
        }
    }

    /// Select the checked construction-time palette for this instance's rounded recipe.
    ///
    /// The four authored colors replace only the admitted track/thumb paint
    /// inputs. Dimensions, label side/baseline, hit region, state and cadence stay
    /// with their existing owners. Explicit appearance retains the framework's
    /// eligible full-control cue. With no override, Theme supplies its ordinary
    /// stock Light/Dark capsule recipe and indicator-local cue qualification, or
    /// the existing rectangular fallback for explicitly customized theme values.
    pub fn with_switch_appearance(mut self, appearance: SwitchAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }

    /// Store an owned label and return this control for builder chaining.
    ///
    /// A present empty label is distinct from an absent label. The indicator and
    /// owned label retain one control and hit region under SPEC-HAL-208/208A.
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Store or replace the owned label, including a present empty string.
    ///
    /// Stores text only; does not itself request layout or schedule a frame.
    pub fn set_label(&mut self, text: impl Into<String>) {
        self.label = Some(text.into());
    }

    /// Store the label side and return this control; the default is trailing.
    ///
    /// Uses LTR flow order without automatic RTL remapping; label ownership and
    /// the unified hit region are unchanged.
    pub fn with_label_side(mut self, side: LabelSide) -> Self {
        self.label_side = side;
        self
    }

    /// Store the label's LTR side without independently admitting layout or a frame.
    pub fn set_label_side(&mut self, side: LabelSide) {
        self.label_side = side;
    }

    /// Change disabled state without changing ON/OFF or emitting a value delta.
    ///
    /// Actual disable immediately clears only local focus/active state; enable
    /// does not restore it. Every real change queues ordinary Update paint
    /// invalidation, while an equal request is a no-op. Framework domain focus,
    /// capture and existing animation custody remain unchanged.
    pub fn set_disabled(&mut self, disabled: bool) {
        if self.state.disabled == disabled {
            return;
        }

        self.state.disabled = disabled;

        if disabled {
            self.state.focused = false;
            self.state.active = false;
        }

        self.paint_dirty = true;
    }

    /// Return the current persistent ON/OFF value.
    pub fn is_on(&self) -> bool {
        self.state.on
    }

    /// Return the current local disabled flag.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Replace the synchronous toggle callback and return this control.
    ///
    /// A semantic value delta invokes it with the new ON/OFF value before optional
    /// binding output. Focus, cancellation and disable setters do not invoke it.
    pub fn on_toggle_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
        self
    }

    /// Replace the callback used for synchronous semantic toggle deltas.
    ///
    /// Uses the same timing and value as [`Self::on_toggle_changed`].
    pub fn set_on_toggle_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
    }

    /// Replace the optional value binding using the existing change writer.
    ///
    /// Interns `key` with `writer`; a semantic toggle writes the new bool after the
    /// callback. Installing the binding does not emit the current value.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Reduce one semantic event, then publish an actual ON/OFF delta.
    ///
    /// Enabled `Activate` returns `Some(new_on)` and synchronously invokes the
    /// callback before optional binding output. `None` may still accompany local
    /// transient changes; disabled events are ignored. This method does not itself
    /// start playback or invalidate retained paint.
    pub fn on_semantic_event(&mut self, event: SwitchEvent) -> Option<bool> {
        let result = reduce_switch(&mut self.state, event);

        if let Some(new_on) = result {
            if let Some(callback) = &mut self.on_toggle_changed {
                callback(new_on);
            }

            // SPEC-HAL-209 INV-F1: Emit via ChangeWriter::set_bool
            if let Some((key, writer)) = &self.binding {
                writer.set_bool(*key, new_on);
            }
        }

        result
    }

    /// Borrow semantic values, including local mirrors rather than domain focus/capture.
    pub fn state(&self) -> &SwitchState {
        &self.state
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
            // Retain cancellation ownership until Update has the capability.
            self.hover_retiring = Some(handle);
        }

        if self.hover_anim.is_none() && self.hover_t != target {
            self.hover_t = target;
            cx.invalidate_paint();
        }
    }

    fn animate_toggle(&mut self, cx: &mut EventContext, on: bool) {
        let target = if on { 1.0 } else { 0.0 };
        self.toggle_target = target;

        if cx.has_animation() {
            for handle in [self.toggle_retiring.take(), self.toggle_anim.take()].into_iter().flatten() {
                cx.cancel_animation(handle);
            }

            self.toggle_anim = cx.start_animation(Animation {
                from:     self.toggle_t,
                to:       target,
                duration: 0.15,
                easing:   Easing::EaseOut,
            });
        } else if let Some(handle) = self.toggle_anim.take() {
            self.toggle_retiring = Some(handle);
        }

        if self.toggle_anim.is_none() && self.toggle_t != target {
            self.toggle_t = target;
        }

        // The semantic endpoint also selects the thumb color at the start sample.
        cx.invalidate_paint();
    }

    fn paint_rounded_indicator(&self, cx: &mut PaintContext, track: RectF, appearance: SwitchAppearance) {
        let extent = track.width.min(track.height);

        if extent <= 0.0
            || ![track.x, track.y, track.width, track.height, track.right(), track.bottom()]
                .into_iter()
                .all(f32::is_finite)
        {
            return;
        }

        let (track_color, thumb_color) = if self.state.on {
            (appearance.on_track(), appearance.on_thumb())
        } else {
            (appearance.off_track(), appearance.off_thumb())
        };

        let (track_color, thumb_color) = if self.state.disabled {
            (
                track_color.lerp(cx.theme.colors.surfaces.content, 0.5).with_alpha(track_color.a),
                thumb_color.lerp(cx.theme.colors.typography.muted, 0.5).with_alpha(thumb_color.a),
            )
        } else {
            let lift = 0.08 * self.hover_t.clamp(0.0, 1.0);
            (track_color.lighten(lift), thumb_color.lighten(lift))
        };

        cx.scene
            .push_rounded_rect(track, track_color, RoundedCorners::uniform(extent * 0.5), LAYER_CONTENT, cx.scene_key);

        if let Some(thumb) = self.rounded_thumb(cx, track) {
            cx.scene
                .push_rounded_rect(thumb, thumb_color, RoundedCorners::uniform(thumb.height * 0.5), LAYER_CONTENT + 2, cx.scene_key);
        }
    }

    fn rounded_thumb(&self, cx: &PaintContext, track: RectF) -> Option<RectF> {
        let extent = track.width.min(track.height);
        let geometry = &cx.theme.geometry.switch;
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

    fn paint_stock_indicator(&self, cx: &mut PaintContext, track: RectF, recipe: SliderTrackRecipe) {
        let extent = track.width.min(track.height);

        if extent <= 0.0 || !extent.is_finite() {
            return;
        }

        let theme = cx.theme;
        let radius = if theme.is_dark() { 2.0_f32.min(extent * 0.5) } else { extent * 0.5 };
        let corners = RoundedCorners::uniform(radius);
        let pixel = if theme.is_dark() { theme.geometry.switch.border_thickness } else { cx.one_px() };
        let (edge, face) = theme.switch_track_recipe(self.state.on, self.hover_t.clamp(0.0, 1.0), self.state.disabled);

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

        if let Some(thumb) = self.rounded_thumb(cx, track) {
            if theme.is_dark() {
                let fill = if self.state.disabled { theme.disabled_control_ink() } else if self.state.on { crate::core::paint::Color::from_hex(0x1b1c1e) } else { recipe.thumb };
                cx.scene.push_rect(thumb, fill, LAYER_CONTENT + 3, None);
            } else {
            let fill = if self.state.disabled {
                recipe.thumb.lerp(theme.colors.typography.muted, 0.2)
            } else {
                recipe.thumb.lerp(recipe.thumb_hover, self.hover_t.clamp(0.0, 1.0))
            };

            cx.scene.begin_clip(track, Some(corners));
            if let Some((offset, blur, color)) = theme.control_contact_shadow() {
                cx.paint_drop_shadow_spread(thumb, thumb.height * 0.5, offset, 0.0, blur, color, LAYER_CONTENT + 2);
            }
            paint_track_thumb_with_edge(cx, thumb, fill, recipe.thumb_edge, self.state.active && !self.state.disabled, false, LAYER_CONTENT + 3);
            cx.scene.end_clip();
            }
        }

        if !self.state.disabled && cx.has_focus_cue() && !cx.has_capture() && theme.ordinary_control_focus() {
            cx.paint_control_focus(track, radius, f32::INFINITY, false, LAYER_CONTENT + 5);
        }
    }
}

impl Default for Switch {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for Switch {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Switch {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let geom = &cx.theme.geometry.switch;
        let track_width = geom.track_width;

        // SPEC-HAL-209 INV-C1: Layout accounts for track + label gap + label text
        let content_width = if let Some(label_text) = &self.label {
            let font_size = cx.theme.typography.font_size;
            let (text_width, _) = cx.theme.ui_body(font_size).measure(cx.text_engine, label_text);
            track_width + geom.label_gap + text_width
        } else {
            track_width
        };

        self.cached_content_width = content_width;
        let width = content_width.min(constraints.max_width);

        // Height = control_height for consistent alignment with TextField/SpinBox/etc.
        let height = cx.theme.geometry.text_field.height;
        let height = height.clamp(constraints.min_height, constraints.max_height);

        self.layout_bounds = Size::new(width, height);

        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let theme = cx.theme;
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
            self.paint_rounded_indicator(cx, snapped_track, appearance);
        } else if let Some(recipe) = theme.slider_track_recipe().filter(|_| theme.ordinary_switch()) {
            self.paint_stock_indicator(cx, snapped_track, recipe);
        } else {
            let hover_t = if self.state.disabled { 0.0 } else { self.hover_t };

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

            let thumb_color = if self.state.disabled {
                theme.colors.typography.muted
            } else if self.state.on {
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

            let text_color = if self.appearance.is_some() && !self.state.disabled {
                theme.colors.typography.primary
            } else {
                theme.field_caption_color(self.state.disabled)
            };
            cx.text_engine.draw(run, label_x, label_y, text_color, LAYER_CONTENT + 3, cx.scene);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                if !matches!(pe.pointer_type, PointerType::Mouse | PointerType::Pen) {
                    return false;
                }

                // SPEC-HAL-209 INV-C3: Full-area hit testing (track + label)
                let (local_x, local_y) = pe.local_pos;
                let inside = local_x >= 0.0 && local_x <= self.layout_bounds.width && local_y >= 0.0 && local_y <= self.layout_bounds.height;

                match pe.kind {
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) || !inside || self.state.active || cx.has_pointer_capture() {
                            return false;
                        }

                        self.on_semantic_event(SwitchEvent::FocusGain);
                        if let Some(new_on) = self.on_semantic_event(SwitchEvent::Activate) {
                            self.animate_toggle(cx, new_on);
                        }

                        self.state.active = true;
                        cx.capture_pointer(PointerButton::Primary);
                        true
                    }
                    PointerEventKind::Move | PointerEventKind::DragStart if cx.has_pointer_capture() && self.state.active && !inside => {
                        self.on_semantic_event(SwitchEvent::Cancel);
                        true
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) || !cx.has_pointer_capture() {
                            return false;
                        }

                        self.on_semantic_event(SwitchEvent::Cancel);
                        true
                    }
                    _ => false,
                }
            }
            // SPEC-HAL-209 INV-B3: Keyboard activation handled by on_keyboard_activate.
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Escape => {
                    if self.state.active {
                        self.on_semantic_event(SwitchEvent::Cancel);
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn paints_own_focus_indicator(&self) -> bool {
        self.appearance.is_none()
    }

    fn touch_target(&self, _hit: crate::core::event::TouchHit) -> Option<crate::core::event::TouchTarget> {
        (!self.state.disabled).then_some(crate::core::event::TouchTarget::Control)
    }

    fn on_touch_tap(&mut self, cx: &mut EventContext, _tap: crate::core::event::TouchTap) -> bool {
        if let Some(value) = self.on_semantic_event(SwitchEvent::Activate) {
            self.animate_toggle(cx, value);
            cx.invalidate_paint();
        }

        true
    }

    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if std::mem::take(&mut self.paint_dirty) {
            cx.invalidate_paint();
        }

        for retiring in [&mut self.hover_retiring, &mut self.toggle_retiring] {
            if let Some(handle) = *retiring {
                match cx.sample_animation::<f32>(handle) {
                    Some(AnimationSample::TypeMismatch) => {
                        panic!("Switch presentation handle must contain f32");
                    }
                    Some(_) => {
                        cx.cancel_animation(handle);
                        *retiring = None;
                    }
                    None => {}
                }
            }
        }

        let previous = (self.hover_t, self.toggle_t);
        let endpoint = if self.state.on { 1.0 } else { 0.0 };
        let semantic_changed = self.toggle_target != endpoint;

        if semantic_changed {
            if let Some(handle) = self.toggle_anim.take() {
                match cx.sample_animation::<f32>(handle) {
                    Some(AnimationSample::TypeMismatch) => {
                        panic!("Switch toggle handle must contain f32");
                    }
                    Some(_) => cx.cancel_animation(handle),
                    None => self.toggle_retiring = Some(handle),
                }
            }

            self.toggle_target = endpoint;
            self.toggle_t = endpoint;
        }

        if let Some(handle) = self.hover_anim {
            self.hover_t = match cx.sample_animation::<f32>(handle) {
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
                    panic!("Switch hover handle must contain f32");
                }
            };
        }

        self.toggle_t = if let Some(handle) = self.toggle_anim {
            match cx.sample_animation::<f32>(handle) {
                Some(AnimationSample::Active(value)) => value,
                Some(AnimationSample::Completed(value)) => {
                    self.toggle_anim = None;
                    value
                }
                Some(AnimationSample::Cancelled | AnimationSample::Missing) => {
                    self.toggle_anim = None;
                    endpoint
                }
                None => {
                    self.toggle_anim = None;
                    self.toggle_retiring = Some(handle);
                    endpoint
                }
                Some(AnimationSample::TypeMismatch) => {
                    panic!("Switch toggle handle must contain f32");
                }
            }
        } else {
            endpoint
        };

        if semantic_changed || previous != (self.hover_t, self.toggle_t) {
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        let endpoint = if self.state.on { 1.0 } else { 0.0 };

        self.paint_dirty
            || self.hover_anim.is_some()
            || self.hover_retiring.is_some()
            || self.toggle_anim.is_some()
            || self.toggle_retiring.is_some()
            || self.toggle_target != endpoint
            || self.toggle_t != endpoint
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(SwitchEvent::FocusGain);
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(SwitchEvent::FocusLoss);
    }

    fn on_pointer_capture_cancel(&mut self, _cx: &mut EventContext, _pointer: crate::core::event::PointerId, _reason: crate::core::event::CancellationReason) {
        self.on_semantic_event(SwitchEvent::Cancel);
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        let result = self.on_semantic_event(SwitchEvent::Activate);

        if let Some(new_on) = result {
            self.animate_toggle(cx, new_on);
        }
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if self.state.disabled {
            return;
        }

        self.animate_hover(cx, 1.0, Easing::EaseOut);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.animate_hover(cx, 0.0, Easing::EaseIn);
    }

    fn on_mount(&mut self) {
        self.paint_dirty = false;
        self.hover_t = 0.0;
        self.hover_target = 0.0;
        self.hover_anim = None;
        self.hover_retiring = None;
        self.toggle_t = if self.state.on { 1.0 } else { 0.0 };
        self.toggle_target = self.toggle_t;
        self.toggle_anim = None;
        self.toggle_retiring = None;
    }

    fn on_unmount(&mut self) {
        self.on_mount();
    }

    fn debug_type_name(&self) -> &'static str {
        "Switch"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{app::RetainedSceneTestHarness, icon::IconRegistry, scene::SceneNode, theme::Theme, widget_tree::WidgetTree},
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn switch_appearance_checks_each_linear_rgba_value() {
        use crate::core::{appearance::SwitchAppearanceError, paint::Color};

        let colors = [
            Color::from_hex(0x42484d).with_alpha(0.2),
            Color::from_hex(0x597c65).with_alpha(0.4),
            Color::from_hex(0xc4c8ca).with_alpha(0.6),
            Color::from_hex(0xe1e7df).with_alpha(0.8),
        ];
        let [off_track, on_track, off_thumb, on_thumb] = colors;
        let appearance = SwitchAppearance::try_new(off_track, on_track, off_thumb, on_thumb).unwrap();
        assert_eq!([appearance.off_track(), appearance.on_track(), appearance.off_thumb(), appearance.on_thumb()], colors,);
        for invalid in [
            Color::from_linear(f32::NAN, 0.0, 0.0, 1.0),
            Color::from_linear(0.0, f32::INFINITY, 0.0, 1.0),
            Color::from_linear(0.0, 0.0, -0.1, 1.0),
            Color::WHITE.with_alpha(1.1),
        ] {
            for index in 0..colors.len() {
                let mut values = colors;
                values[index] = invalid;
                let [off_track, on_track, off_thumb, on_thumb] = values;
                assert_eq!(SwitchAppearance::try_new(off_track, on_track, off_thumb, on_thumb), Err(SwitchAppearanceError::InvalidColor),);
            }
        }
    }

    #[test]
    fn switch_rounded_recipe_preserves_layout_and_uses_the_binary_palette() {
        use crate::{
            core::{animation::Timeline, paint::Color},
            widgets::radio_button::tests::radio_paint,
        };

        let off_track = Color::from_hex(0x42484d).with_alpha(0.6);
        let on_track = Color::from_hex(0x597c65).with_alpha(0.7);
        let off_thumb = Color::from_hex(0xc4c8ca).with_alpha(0.8);
        let on_thumb = Color::from_hex(0xe1e7df).with_alpha(0.9);
        let appearance = SwitchAppearance::try_new(off_track, on_track, off_thumb, on_thumb).unwrap();
        let mut theme = Theme::dark();
        theme.geometry.switch.track_width = 41.3;
        theme.geometry.switch.track_height = 18.2;
        theme.geometry.switch.thumb_inset = 2.4;
        theme.geometry.switch.thumb_diameter = 11.2;
        let timeline = Timeline::new();
        let paint = |control: &Switch, scale, rect| {
            radio_paint(&timeline, &theme, |cx| {
                cx.scale_factor = scale;
                control.paint(cx, rect, &[]);
            })
        };
        for side in [LabelSide::Leading, LabelSide::Trailing] {
            let stock = Switch::default().with_label("Enabled").with_label_side(side);
            let rounded = Switch::on(false).with_label("Enabled").with_label_side(side).with_switch_appearance(appearance);
            assert!(stock.paints_own_focus_indicator());
            assert!(!rounded.paints_own_focus_indicator());
            let measure = |control: Switch| {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(control), None, 0);
                RetainedSceneTestHarness::new().frame(
                    &mut tree,
                    root,
                    Constraints::loose(Size::new(240.0, 100.0)),
                    &theme,
                    &mut FontManagerTextEngine::new(),
                    &IconRegistry::new(&[]),
                );
                let rect = tree.get_absolute_paint_rect(root).unwrap();
                let y = rect.y + rect.height * 0.5;
                for x in [rect.x + 2.0, rect.right() - 2.0] {
                    assert_eq!(tree.hit_test(x, y).unwrap().widget_id, tree.node(root).unwrap().id);
                }
                rect
            };
            let rect = measure(rounded);
            assert_eq!(rect, measure(stock));

            for scale in [1.0, 1.25, 2.0] {
                let stock = paint(&Switch::new().with_label("Enabled").with_label_side(side), scale, rect);
                let SceneNode::RoundedRect(stock_track) = &stock[0] else {
                    panic!("stock track")
                };
                let Some(SceneNode::Text(stock_label)) = stock.last() else {
                    panic!("stock label")
                };
                let mut positions = Vec::new();
                for (on, progress, hover, disabled) in [
                    (false, 0.0, 0.0, false),
                    (true, 0.5, 0.5, false),
                    (true, 1.0, 1.0, true),
                    (false, 0.0, 1.0, true),
                ] {
                    let mut control = Switch::on(on).with_label("Enabled").with_label_side(side).with_switch_appearance(appearance);
                    control.toggle_t = progress;
                    control.hover_t = hover;
                    control.set_disabled(disabled);
                    let nodes = paint(&control, scale, rect);
                    let [SceneNode::RoundedRect(track), SceneNode::RoundedRect(thumb), SceneNode::Text(label)] = nodes.as_slice() else {
                        panic!("rounded track, thumb, label expected")
                    };
                    let [track_base, thumb_base] = if on { [on_track, on_thumb] } else { [off_track, off_thumb] };
                    let [track_color, thumb_color] = if disabled {
                        [
                            track_base.lerp(theme.colors.surfaces.content, 0.5).with_alpha(track_base.a),
                            thumb_base.lerp(theme.colors.typography.muted, 0.5).with_alpha(thumb_base.a),
                        ]
                    } else {
                        [track_base.lighten(0.08 * hover), thumb_base.lighten(0.08 * hover)]
                    };
                    assert_eq!(track.color, track_color.into());
                    assert_eq!(thumb.color, thumb_color.into());
                    assert_eq!(track.rect, stock_track.rect);
                    assert_eq!(label.position, stock_label.position);
                    assert_eq!((track.z_index, thumb.z_index, label.z_index), (LAYER_CONTENT, LAYER_CONTENT + 2, LAYER_CONTENT + 3));
                    let bounds = track.rect;
                    let extent = bounds.width.min(bounds.height);
                    let inset = snap_to_physical(2.4, scale).clamp(0.0, extent * 0.5);
                    let diameter = snap_to_physical(11.2, scale).min(extent - 2.0 * inset);
                    let left = bounds.x + inset;
                    let travel = bounds.width - 2.0 * inset - diameter;
                    assert_eq!(track.radius, extent * 0.5);
                    assert_eq!(thumb.radius, diameter * 0.5);
                    assert_eq!(
                        thumb.rect,
                        RectF::new(
                            snap_to_physical(left + travel * progress, scale).clamp(left, left + travel),
                            bounds.y + (bounds.height - diameter) * 0.5,
                            diameter,
                            diameter,
                        ),
                    );
                    positions.push(thumb.rect.x);
                }
                assert!(positions[0] < positions[1] && positions[1] < positions[2]);
                assert_eq!(positions[0], positions[3]);
            }
        }
    }

    #[test]
    fn switch_rounded_focus_indicator_encloses_the_owned_label() {
        use crate::core::{
            event::{InteractionDomains, WindowId},
            event_router::EventRouter,
            paint::{Color, LAYER_FOCUS},
        };

        fn collect_focus(nodes: &[SceneNode], rects: &mut Vec<RectF>) {
            for node in nodes {
                match node {
                    SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS => {
                        rects.push(border.rect);
                    }
                    SceneNode::RetainedFragment(fragment) => collect_focus(&fragment.children, rects),
                    _ => {}
                }
            }
        }

        let appearance = SwitchAppearance::try_new(Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE).unwrap();
        let theme = Theme::dark();
        for rounded in [false, true] {
            let control = Switch::new().with_label("Enabled");
            let control = if rounded { control.with_switch_appearance(appearance) } else { control };
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(control), None, 0);
            let owner = tree.node(root).unwrap().id;
            let mut domains = InteractionDomains::new();
            EventRouter::new().request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            let frame = RetainedSceneTestHarness::new().frame_with_appearance(
                &mut tree,
                root,
                Constraints::loose(Size::new(240.0, 100.0)),
                &theme,
                &mut FontManagerTextEngine::new(),
                &IconRegistry::new(&[]),
                &domains,
                WindowId::PRIMARY,
            );
            let rect = tree.get_absolute_paint_rect(root).unwrap();
            assert!(rect.width > theme.geometry.switch.track_width);
            let mut focus = Vec::new();
            collect_focus(&frame.scene_root, &mut focus);
            if rounded {
                assert_eq!(focus, vec![rect]);
            } else {
                assert!(focus.is_empty());
            }
        }
    }

    #[test]
    fn switch_primary_down_commits_once_through_routed_release_cancel_and_retirement() {
        use crate::{
            core::{
                app::{AppContext, ModalStack, ScreenContext, ScreenStack},
                event::{
                    CancellationReason, FusedInputEvent, InteractionDomainId, InteractionDomains, Modifiers, PhysicalKeyCode, PointerButtonsState,
                    PointerDevice, PointerId, RawInputEvent, TouchPhase, WindowId,
                },
                event_router::EventRouter,
                input_fusion::InputFusion,
                math::Point,
                widget_tree::WidgetAccessError,
            },
            model::form_binder::FormBinder,
            runtime::binding_registry::BindingRegistry,
            widgets::{flex::Flex, label::Label},
        };
        use std::cell::RefCell;
        use web_time::Instant;

        let mut binder = FormBinder::new();
        let notifications = Rc::new(RefCell::new(Vec::new()));
        let observed = notifications.clone();
        let mut control = Switch::new().with_label("Enabled").on_toggle_changed(move |on| observed.borrow_mut().push(on));
        control.set_binding("enabled", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let handle = tree.widget_handle::<Switch>(node).unwrap();
        let peer = tree.add_child(root, Box::new(Label::new("Peer")), None, 0);
        let peer_handle = tree.widget_handle::<Label>(peer).unwrap();
        let theme = Theme::dark();
        let mut domains = InteractionDomains::new();
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame_with_appearance(
            &mut tree,
            root,
            Constraints::loose(Size::new(360.0, 100.0)),
            &theme,
            &mut text,
            &IconRegistry::new(&[]),
            &domains,
            WindowId::PRIMARY,
        );
        let rect = tree.get_absolute_paint_rect(node).unwrap();
        let y = rect.y + rect.height * 0.5;
        let track = Point::new(rect.x + 2.0, y);
        let label = Point::new(rect.right() - 2.0, y);
        let outside = Point::new(rect.right() + 4.0, y);
        let time = Instant::now();
        let press = |pos, button, click_count| FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time,
            pos,
            device: PointerDevice::Mouse,
            button,
            click_count,
        };
        let down = |pos| press(pos, PointerButton::Primary, 1);
        let up = |pos| FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time,
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        };
        let move_to = |pos, primary| FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time,
            pos,
            delta: (1.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState { primary, ..Default::default() },
        };
        let focus = |focused| FusedInputEvent::FocusChanged {
            window_id: WindowId::PRIMARY,
            time,
            focused,
        };

        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let mut previous_count = 0;
        for (stage, input, disabled, on, count, captured) in [
            ("hover", move_to(track, false), false, false, 0, false),
            ("track down", down(track), false, true, 1, true),
            ("duplicate held down", down(track), false, true, 1, true),
            ("held inside", move_to(label, true), false, true, 1, true),
            ("track up", up(track), false, true, 1, false),
            ("unpaired up", up(track), false, true, 1, false),
            ("label down", press(label, PointerButton::Primary, 2), false, false, 2, true),
            ("label up", up(label), false, false, 2, false),
            ("outside down", down(outside), false, false, 2, false),
            ("outside start", up(track), false, false, 2, false),
            ("non-primary down", press(track, PointerButton::Secondary, 1), false, false, 2, false),
            ("exit down", press(track, PointerButton::Primary, 3), false, true, 3, true),
            ("exit move", move_to(outside, true), false, true, 3, true),
            ("reentry", move_to(track, true), false, true, 3, true),
            ("cancelled up", up(track), false, true, 3, false),
            ("outside release down", down(track), false, false, 4, true),
            ("outside release", up(outside), false, false, 4, false),
            ("before focus loss", down(track), false, true, 5, true),
            ("focus loss", focus(false), false, true, 5, false),
            ("focus gain", focus(true), false, true, 5, false),
            ("up after focus loss", up(track), false, true, 5, false),
            ("disabled down", down(track), true, true, 5, false),
            ("disabled up", up(track), true, true, 5, false),
            ("before disable", down(track), false, false, 6, true),
            ("disabled during press", up(track), true, false, 6, false),
            ("fresh down", down(track), false, true, 7, true),
            ("fresh up", up(track), false, true, 7, false),
        ] {
            tree.node_mut(node)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Switch>()
                .unwrap()
                .set_disabled(disabled);
            router.route_input_event(&mut tree, input, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            let control = tree.read_widget(&handle, |control| control.is_on()).unwrap();
            assert_eq!(control, on, "{stage}: Switch state");
            assert_eq!(notifications.borrow().len(), count, "{stage}: callback count");
            assert_eq!(domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE), captured, "{stage}: pointer capture",);
            let mut written = None;
            binder.bind(&screen, |binding| written = binding.bool("enabled").take());
            assert_eq!(written, (count != previous_count).then_some(on), "{stage}: binding");
            previous_count = count;
        }
        let take = |binder: &mut FormBinder| {
            let mut written = None;
            binder.bind(&screen, |binding| written = binding.bool("enabled").take());
            written
        };
        router.route_input_event(&mut tree, down(track), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(take(&mut binder), Some(false));
        router.cancel_pointer_session_with_tree(&mut tree, PointerId::MOUSE, CancellationReason::SystemCancel, domains.primary_state_mut());
        assert_eq!(tree.read_widget(&handle, |control| (control.is_on(), control.state.active)), Ok((false, false)));
        assert!(!domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
        router.route_input_event(&mut tree, up(track), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(take(&mut binder), None);

        router.route_input_event(&mut tree, down(label), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(take(&mut binder), Some(true));
        let escape = FusedInputEvent::KeyDown {
            window_id: WindowId::PRIMARY,
            time,
            key_code: KeyCode::Escape,
            physical_key: PhysicalKeyCode::Escape,
            reservation: None,
            modifiers: Modifiers::default(),
            repeat: false,
        };
        router.route_input_event(&mut tree, escape, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        router.route_input_event(&mut tree, up(label), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(tree.read_widget(&handle, |control| (control.is_on(), control.state.active)), Ok((true, false)));
        assert_eq!(take(&mut binder), None);

        router.route_input_event(&mut tree, down(track), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(take(&mut binder), Some(false));
        tree.remove_node(node);
        assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
        let mut successor = Switch::new().with_label("Enabled");
        successor.set_binding("enabled", binder.writer());
        let successor = tree.add_child(root, Box::new(successor), None, 0);
        let successor_handle = tree.widget_handle::<Switch>(successor).unwrap();
        harness.frame_with_appearance(
            &mut tree,
            root,
            Constraints::loose(Size::new(360.0, 100.0)),
            &theme,
            &mut text,
            &IconRegistry::new(&[]),
            &domains,
            WindowId::PRIMARY,
        );
        let current = tree.get_absolute_paint_rect(successor).unwrap();
        let current_point = Point::new(current.x + 2.0, current.y + current.height * 0.5);
        router.route_input_event(&mut tree, up(current_point), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(tree.read_widget(&successor_handle, |control| control.is_on()), Ok(false), "stale release cannot activate a new Bool mount");
        assert_eq!(take(&mut binder), None);
        assert!(!domains.primary_state().pointer_capture_manager.is_captured(PointerId::MOUSE));
        router.route_input_event(&mut tree, down(current_point), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(tree.read_widget(&successor_handle, |control| control.is_on()), Ok(true));
        assert_eq!(take(&mut binder), Some(true));
        router.route_input_event(&mut tree, up(current_point), Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        assert_eq!(take(&mut binder), None);
        assert_eq!(tree.resolve_widget(&peer_handle), Ok(peer));
        assert_eq!(notifications.borrow().as_slice(), &[true, false, true, false, true, false, true, false, true, false]);

        let mut fusion = InputFusion::new();
        for (stage, phase, pos, on, written) in [
            ("touch down", TouchPhase::Started, current_point, true, None),
            ("qualified touch tap", TouchPhase::Ended, current_point, false, Some(false)),
            ("unpaired touch end", TouchPhase::Ended, current_point, false, None),
            ("touch before motion", TouchPhase::Started, current_point, false, None),
            ("touch motion cancels tap", TouchPhase::Moved, Point::new(current_point.x + 14.0, current_point.y), false, None),
            ("moved touch end", TouchPhase::Ended, Point::new(current_point.x + 14.0, current_point.y), false, None),
            ("touch before cancellation", TouchPhase::Started, current_point, false, None),
            ("touch cancelled", TouchPhase::Cancelled, current_point, false, None),
            ("fresh touch down", TouchPhase::Started, current_point, false, None),
            ("fresh qualified tap", TouchPhase::Ended, current_point, true, Some(true)),
        ] {
            let mut pending = Vec::new();
            fusion.process_raw_with_gesture_sessions(
                RawInputEvent::Touch {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    contact_id: 17,
                    phase,
                    pos,
                },
                InteractionDomainId::PRIMARY,
                &mut domains.primary_state_mut().gesture_registry,
                &tree,
                None,
                &mut pending,
            );
            for input in pending {
                router.route_session_input_event(&mut tree, input, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            assert_eq!(tree.read_widget(&successor_handle, |control| control.is_on()), Ok(on), "{stage}");
            assert_eq!(take(&mut binder), written, "{stage}");
        }
        for (key_code, physical_key, expected) in [(KeyCode::Space, PhysicalKeyCode::Space, false), (KeyCode::Enter, PhysicalKeyCode::Enter, true)] {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            assert_eq!(tree.read_widget(&successor_handle, |control| control.is_on()), Ok(expected));
            assert_eq!(take(&mut binder), Some(expected));
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyUp {
                    window_id: WindowId::PRIMARY,
                    time,
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            assert_eq!(take(&mut binder), None);
        }
    }

    #[test]
    fn switch_direct_pen_commits_once_and_raw_touch_does_not_activate() {
        use crate::{
            core::{
                event::{CancellationReason, KeyboardAuthorityMode, Modifiers, PointerEvent, PointerId},
                widget::LayoutContext,
            },
            utils::id::TreeWidgetId,
        };
        use std::cell::RefCell;

        let notifications = Rc::new(RefCell::new(Vec::new()));
        let observed = notifications.clone();
        let mut control = Switch::new().with_label("Enabled").on_toggle_changed(move |on| observed.borrow_mut().push(on));
        let mut tree = WidgetTree::new();
        let mut text = FontManagerTextEngine::new();
        let theme = Theme::dark();
        control.layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::loose(Size::new(360.0, 100.0)), &[]);
        let mut cx =
            EventContext::new(TreeWidgetId::from_raw(1), &mut tree, 0, std::ptr::null_mut(), None, None, false, false, KeyboardAuthorityMode::Navigation);
        let mut pointer = PointerEvent {
            id:           PointerId(27),
            global_pos:   (2.0, 2.0),
            local_pos:    (2.0, 2.0),
            kind:         PointerEventKind::Down,
            button:       Some(PointerButton::Primary),
            modifiers:    Modifiers::default(),
            pointer_type: PointerType::Touch,
        };
        assert!(!control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        assert!(notifications.borrow().is_empty());
        pointer.pointer_type = PointerType::Pen;
        pointer.button = Some(PointerButton::Secondary);
        assert!(!control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        pointer.button = Some(PointerButton::Primary);
        assert!(control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        assert!(control.is_on() && control.state.active);
        assert_eq!(*notifications.borrow(), [true]);
        assert!(!control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        control.on_pointer_capture_cancel(&mut cx, pointer.id, CancellationReason::SystemCancel);
        assert!(control.is_on() && !control.state.active);
        assert_eq!(*notifications.borrow(), [true]);
        pointer.kind = PointerEventKind::Up;
        assert!(!control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        pointer.kind = PointerEventKind::DoubleClick;
        assert!(control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        assert!(!control.is_on() && control.state.active);
        control.on_blur(&mut cx);
        assert!(!control.is_on() && !control.state.active);
        pointer.kind = PointerEventKind::TripleClick;
        assert!(control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        assert!(control.is_on() && control.state.active);
        assert!(control.state.focused);
        let value_before_disable = control.is_on();
        let output_before_disable = notifications.borrow().clone();

        control.set_disabled(true);
        assert!(control.is_on() && !control.state.active);
        assert!(!control.state.focused);
        assert_eq!(control.is_on(), value_before_disable);
        assert_eq!(*notifications.borrow(), output_before_disable);
        let disabled = control.state.clone();
        control.set_disabled(true);
        assert_eq!(control.state, disabled);
        assert_eq!(*notifications.borrow(), output_before_disable);

        pointer.kind = PointerEventKind::Down;
        assert!(!control.handle_event(&mut cx, &Event::Pointer(pointer.clone()), EventPhase::Target));
        control.set_disabled(false);
        assert!(!control.state.focused && !control.state.active);
        assert_eq!(control.is_on(), value_before_disable);
        assert_eq!(*notifications.borrow(), output_before_disable);
        let enabled = control.state.clone();
        control.set_disabled(false);
        assert_eq!(control.state, enabled);
        assert_eq!(*notifications.borrow(), output_before_disable);

        assert!(control.handle_event(&mut cx, &Event::Pointer(pointer), EventPhase::Target));
        assert!(!control.is_on() && control.state.active);
        assert_eq!(*notifications.borrow(), [true, false, true, false]);
    }

    #[test]
    fn switch_presentation_update_and_retained_settlement() {
        use crate::{
            core::{
                animation::{AnimationContext, Timeline},
                app::{AppContext, ModalStack, ScreenContext, ScreenStack},
                event::{InteractionDomains, WindowId},
                event_router::EventRouter,
                rect_authority::UpdateAuthorityGuard,
            },
            model::form_binder::FormBinder,
            widgets::{flex::Flex, label::Label, radio_button::tests::radio_paint},
        };
        use std::sync::Arc;

        fn switch(tree: &WidgetTree, node: NodeId) -> &Switch {
            tree.node(node).unwrap().widget.as_any().downcast_ref().unwrap()
        }
        fn switch_mut(tree: &mut WidgetTree, node: NodeId) -> &mut Switch {
            tree.node_mut(node).unwrap().widget.as_any_mut().downcast_mut().unwrap()
        }
        fn publish(tree: &mut WidgetTree, node: NodeId, animation: Option<AnimationContext<'_>>) -> bool {
            let _update = UpdateAuthorityGuard::enter();
            let mut cx = UpdateContext::new(animation);
            cx.begin_widget_update_for_owner(tree.node(node).unwrap().id);
            switch_mut(tree, node).update(0.0, &mut cx);
            let (paint, subtree, layout) = cx.take_widget_invalidations();
            assert!(!subtree && !layout);
            if paint {
                tree.mark_paint_dirty(node);
            }
            paint
        }

        let theme = Theme::default();
        let mut binder = FormBinder::new();
        let calls = Rc::new(Cell::new(0));
        let observed = calls.clone();
        let mut control = Switch::new()
            .with_label("Dark")
            .with_label_side(LabelSide::Leading)
            .on_toggle_changed(move |_| observed.set(observed.get() + 1));
        control.set_binding("dark", binder.writer());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(12.0)), None, 0);
        let node = tree.add_child(root, Box::new(control), None, 0);
        let peer = tree.add_child(root, Box::new(Label::new("Stable peer")), None, 1);
        let owner = tree.node(node).unwrap().id;
        let peer_id = tree.node(peer).unwrap().id;
        let root_id = tree.node(root).unwrap().id;
        let geometry = |tree: &WidgetTree| {
            [root, node, peer].map(|id| {
                let entry = tree.node(id).unwrap();
                (entry.id, entry.widget.id(), tree.get_absolute_paint_rect(id).unwrap(), entry.layout_epoch)
            })
        };
        let presentation = |tree: &WidgetTree| {
            let value = switch(tree, node);
            (
                value.hover_t,
                value.hover_target,
                value.hover_anim,
                value.hover_retiring,
                value.toggle_t,
                value.toggle_target,
                value.toggle_anim,
                value.toggle_retiring,
            )
        };
        let mut app = AppContext::new(theme.clone());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let screen = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
        let take_binding = |binder: &mut FormBinder| {
            let mut value = None;
            binder.bind(&screen, |binding| value = binding.bool("dark").take());
            value
        };
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let mut harness = RetainedSceneTestHarness::new();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let frame = |tree: &mut WidgetTree, harness: &mut RetainedSceneTestHarness, text: &mut FontManagerTextEngine, domains: &InteractionDomains| {
            harness.frame_with_appearance(tree, root, Constraints::tight(Size::new(300.0, 100.0)), &theme, text, &icons, domains, WindowId::PRIMARY)
        };
        let primitive_geometry = |nodes: &[SceneNode]| {
            let track = nodes
                .iter()
                .find_map(|node| match node {
                    SceneNode::RoundedRect(track) if track.z_index == LAYER_CONTENT => {
                        assert_eq!(track.radius, track.rect.height * 0.5);
                        Some(track.rect)
                    }
                    _ => None,
                })
                .unwrap();
            let thumb = nodes
                .iter()
                .find_map(|node| match node {
                    SceneNode::Clip(clip) => clip.children.iter().find_map(|node| match node {
                        SceneNode::GradientRect(thumb) if thumb.z_index == LAYER_CONTENT + 3 => {
                            assert_eq!(thumb.rect.width, thumb.rect.height);
                            assert_eq!(thumb.radius, thumb.rect.height * 0.5);
                            Some(thumb.rect)
                        }
                        _ => None,
                    }),
                    _ => None,
                })
                .unwrap();
            let label = nodes
                .iter()
                .find_map(|node| match node {
                    SceneNode::Text(label) => Some((label.text.clone(), label.position, label.font_size)),
                    _ => None,
                })
                .unwrap();
            (track, thumb, label)
        };

        harness.advance_transition_time(0.0);
        assert!(frame(&mut tree, &mut harness, &mut text, &domains).scene_built);
        let bounds = geometry(&tree);
        let rest = harness.local_fragment(owner).unwrap();
        let initial = primitive_geometry(&rest);
        let track_colors = |nodes: &[SceneNode]| {
            nodes
                .iter()
                .find_map(|node| match node {
                    SceneNode::GradientRect(track) if track.z_index == LAYER_CONTENT + 1 => {
                        Some((track.gradient.stops[0].color, track.gradient.stops[1].color))
                    }
                    _ => None,
                })
                .unwrap()
        };
        use crate::core::paint::Color;
        assert_eq!(track_colors(&rest), (Color::from_hex(0xc8cacc), Color::from_hex(0xdadcdd)));
        let peer_fragment = harness.local_fragment(peer_id).unwrap();
        let root_fragment = harness.local_fragment(root_id).unwrap();
        let hit = tree.hit_test(bounds[1].2.x + 1.0, bounds[1].2.y + 1.0).unwrap();
        router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, Some(owner), Some(harness.animation_context()), domains.primary_state_mut());
        let (first_hover, first_toggle) = (switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap());
        for handle in [first_hover, first_toggle] {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Active(0.0));
        }
        assert_eq!(calls.get(), 1);
        assert_eq!(take_binding(&mut binder), Some(true));
        frame(&mut tree, &mut harness, &mut text, &domains);
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (0.0, 0.0));
        assert!(switch(&tree, node).needs_update());
        assert!(!switch(&tree, node).needs_animation());

        harness.advance_transition_time(0.04);
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        let intermediate = presentation(&tree);
        assert!(intermediate.0 > 0.0 && intermediate.0 < 1.0);
        assert!(intermediate.4 > 0.0 && intermediate.4 < 1.0);
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        let semantic = switch(&tree, node).state.clone();
        for _ in 0..2 {
            let nodes = radio_paint(&Timeline::new(), &theme, |cx| {
                switch(&tree, node).paint(cx, bounds[1].2, &[]);
            });
            let actual = primitive_geometry(&nodes);
            assert_eq!((actual.0, actual.2), (initial.0, initial.2.clone()));
            assert!(actual.1.x > initial.1.x);
            let lift = 0.08 * intermediate.0;
            assert_eq!(track_colors(&nodes), (Color::from_hex(0x4ca9e7).lighten(lift), Color::from_hex(0x2787cd).lighten(lift),));
            assert_eq!(presentation(&tree), intermediate);
            assert_eq!(switch(&tree, node).state, semantic);
        }
        assert_eq!(take_binding(&mut binder), None);
        assert_eq!(calls.get(), 1);
        frame(&mut tree, &mut harness, &mut text, &domains);

        // Retarget both live effects from the last Update publication.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        for handle in [first_hover, first_toggle] {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Cancelled);
        }
        for (handle, value) in [
            (switch(&tree, node).hover_anim.unwrap(), intermediate.0),
            (switch(&tree, node).toggle_anim.unwrap(), intermediate.4),
        ] {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Active(value));
        }
        assert_eq!(take_binding(&mut binder), Some(false));
        let completing = [switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap()];
        harness.advance_transition_time(0.20);
        for handle in completing {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Completed(0.0));
        }
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (0.0, 0.0));
        assert!(switch(&tree, node).hover_anim.is_none() && switch(&tree, node).toggle_anim.is_none());
        assert!(!switch(&tree, node).needs_update());
        let completed = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(completed.scene_built && !completed.needs_next_frame);
        let settled_owner = harness.local_fragment(owner).unwrap();
        assert_eq!(primitive_geometry(&settled_owner).1, initial.1);
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&settled_owner, &harness.local_fragment(owner).unwrap()));

        // Cancellation retains hover's publication, but the thumb reaches its boolean endpoint.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, Some(owner), Some(harness.animation_context()), domains.primary_state_mut());
        assert_eq!(take_binding(&mut binder), Some(true));
        harness.advance_transition_time(0.24);
        frame(&mut tree, &mut harness, &mut text, &domains);
        let hover_sample = switch(&tree, node).hover_t;
        for handle in [switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap()] {
            harness.animation_context().cancel(handle);
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Cancelled);
        }
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (hover_sample, 1.0));
        assert!(!switch(&tree, node).needs_update());
        assert_eq!(take_binding(&mut binder), None);
        assert_eq!(calls.get(), 3);
        frame(&mut tree, &mut harness, &mut text, &domains);

        // Skip the completion observation window: Missing is a target fallback, not Completed.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        let missed = [switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap()];
        assert_eq!(take_binding(&mut binder), Some(false));
        harness.advance_transition_time(0.50);
        harness.advance_transition_time(0.51);
        for handle in missed {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Missing);
        }
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (0.0, 0.0));
        assert!(!switch(&tree, node).needs_update());
        assert_eq!(take_binding(&mut binder), None);
        frame(&mut tree, &mut harness, &mut text, &domains);

        // Capability-free starts settle statically and emit each semantic change once.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        router.update_hover(&mut tree, Some(owner), None, domains.primary_state_mut());
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (1.0, 1.0));
        assert!(!switch(&tree, node).needs_update());
        assert_eq!(take_binding(&mut binder), Some(true));
        frame(&mut tree, &mut harness, &mut text, &domains);

        // Capability-free replacement retains the admitted IDs until a real Update cancels them.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        assert_eq!(take_binding(&mut binder), Some(false));
        let retiring = [switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap()];
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), None));
        router.update_hover(&mut tree, Some(owner), None, domains.primary_state_mut());
        assert_eq!(take_binding(&mut binder), Some(true));
        assert_eq!((switch(&tree, node).hover_retiring, switch(&tree, node).toggle_retiring), (Some(retiring[0]), Some(retiring[1])));
        assert!(!publish(&mut tree, node, None));
        for handle in retiring {
            assert!(matches!(harness.animation_context().sample::<f32>(handle), AnimationSample::Active(_)));
        }
        assert!(switch(&tree, node).needs_update());
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        for handle in retiring {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Cancelled);
        }
        assert!(!switch(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);

        // The normal harness always supplies capability; explicitly exercise Update None here.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        router.update_hover(&mut tree, None, Some(harness.animation_context()), domains.primary_state_mut());
        assert_eq!(take_binding(&mut binder), Some(false));
        let unavailable = [switch(&tree, node).hover_anim.unwrap(), switch(&tree, node).toggle_anim.unwrap()];
        assert!(publish(&mut tree, node, None));
        assert_eq!((switch(&tree, node).hover_t, switch(&tree, node).toggle_t), (0.0, 0.0));
        assert!(switch(&tree, node).hover_anim.is_none() && switch(&tree, node).toggle_anim.is_none());
        for handle in unavailable {
            assert!(matches!(harness.animation_context().sample::<f32>(handle), AnimationSample::Active(_)));
        }
        assert!(!publish(&mut tree, node, Some(harness.animation_context())));
        for handle in unavailable {
            assert_eq!(harness.animation_context().sample::<f32>(handle), AnimationSample::Cancelled);
        }
        frame(&mut tree, &mut harness, &mut text, &domains);

        // A direct semantic change supersedes an older opposite transition before it can publish.
        assert!(router.activate_focused_widget(&mut tree, domains.primary_state_mut(), Some(harness.animation_context())));
        let obsolete = switch(&tree, node).toggle_anim.unwrap();
        assert_eq!(take_binding(&mut binder), Some(true));
        assert_eq!(switch_mut(&mut tree, node).on_semantic_event(SwitchEvent::Activate), Some(false));
        assert_eq!(take_binding(&mut binder), Some(false));
        assert!(publish(&mut tree, node, Some(harness.animation_context())));
        assert_eq!(harness.animation_context().sample::<f32>(obsolete), AnimationSample::Cancelled);
        assert_eq!(switch(&tree, node).toggle_t, 0.0);
        assert!(!switch(&tree, node).needs_update());
        frame(&mut tree, &mut harness, &mut text, &domains);
        let final_owner = harness.local_fragment(owner).unwrap();
        let idle = frame(&mut tree, &mut harness, &mut text, &domains);
        assert!(!idle.scene_built && !idle.needs_next_frame);
        assert!(Arc::ptr_eq(&final_owner, &harness.local_fragment(owner).unwrap()));
        assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
        assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
        assert_eq!(geometry(&tree), bounds);
        let final_geometry = primitive_geometry(&final_owner);
        assert_eq!(final_geometry, initial);
        let final_hit = tree.hit_test(bounds[1].2.x + 1.0, bounds[1].2.y + 1.0).unwrap();
        assert_eq!((final_hit.widget_id, final_hit.local_pos, final_hit.absolute_bounds), (hit.widget_id, hit.local_pos, hit.absolute_bounds));
        assert_eq!(calls.get(), 10);
        assert_eq!(take_binding(&mut binder), None);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));

        // Local state clears immediately; ordinary Update republishes settled paint.
        let steady_state = switch(&tree, node).state.clone();
        let steady_presentation = presentation(&tree);

        for (disabled, ink) in [(true, theme.colors.typography.muted), (false, theme.colors.typography.primary)] {
            let before = harness.local_fragment(owner).unwrap();
            switch_mut(&mut tree, node).set_disabled(disabled);
            let mut expected = steady_state.clone();
            expected.disabled = disabled;
            expected.focused = false;
            expected.active = false;
            assert_eq!(switch(&tree, node).state, expected);
            assert_eq!(presentation(&tree), steady_presentation);
            assert!(switch(&tree, node).needs_update());
            assert!(!switch(&tree, node).needs_animation());
            assert!(!tree.node(node).unwrap().dirty_paint);

            let changed = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(changed.scene_built && changed.visual_changed && !changed.needs_next_frame);
            assert!(!switch(&tree, node).needs_update() && !switch(&tree, node).needs_animation());
            let fragment = harness.local_fragment(owner).unwrap();
            assert!(!Arc::ptr_eq(&before, &fragment));
            assert_eq!(primitive_geometry(&fragment), initial);
            let label_ink = fragment
                .iter()
                .find_map(|node| match node {
                    SceneNode::Text(label) => Some(label.color),
                    _ => None,
                })
                .unwrap();
            assert_eq!(label_ink, crate::core::scene::Color::from(ink));
            assert_eq!(geometry(&tree), bounds);
            let current_hit = tree.hit_test(bounds[1].2.x + 1.0, bounds[1].2.y + 1.0).unwrap();
            assert_eq!((current_hit.widget_id, current_hit.local_pos, current_hit.absolute_bounds), (hit.widget_id, hit.local_pos, hit.absolute_bounds));
            assert_eq!(switch(&tree, node).state, expected);
            assert_eq!(presentation(&tree), steady_presentation);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert!(!tree.node(node).unwrap().dirty_layout);
            assert_eq!(calls.get(), 10);
            assert_eq!(take_binding(&mut binder), None);

            switch_mut(&mut tree, node).set_disabled(disabled);
            assert!(!switch(&tree, node).needs_update());
            assert_eq!(switch(&tree, node).state, expected);
            let quiet = frame(&mut tree, &mut harness, &mut text, &domains);
            assert!(!quiet.scene_built && !quiet.visual_changed && !quiet.needs_next_frame);
            assert!(Arc::ptr_eq(&fragment, &harness.local_fragment(owner).unwrap()));
            assert!(Arc::ptr_eq(&peer_fragment, &harness.local_fragment(peer_id).unwrap()));
            assert!(Arc::ptr_eq(&root_fragment, &harness.local_fragment(root_id).unwrap()));
            assert_eq!(calls.get(), 10);
            assert_eq!(take_binding(&mut binder), None);
        }

        // Local lifecycle reset is distinct from native App's owner cancellation on teardown.
        let value = switch_mut(&mut tree, node);
        assert_eq!(value.on_semantic_event(SwitchEvent::Activate), Some(true));
        let semantic = value.state.clone();
        value.on_unmount();
        value.on_mount();
        assert_eq!(value.state, semantic);
        assert_eq!(value.label.as_deref(), Some("Dark"));
        assert_eq!((value.hover_t, value.toggle_t), (0.0, 1.0));
        assert!(!value.needs_update() && !value.needs_animation());
        assert_eq!(calls.get(), 11);
        assert_eq!(take_binding(&mut binder), Some(true));
    }

    #[test]
    fn switch_thumb_geometry_follows_theme_and_preserves_label() {
        use crate::core::text_engine::TextEngine;

        // Explicit product colors retain the existing rectangular geometry.
        let mut product = Theme::dark();
        product.colors.controls.background = product.colors.controls.background.lighten(0.1);
        let mut custom = product.clone();
        custom.geometry.switch.track_width = 46.0;
        custom.geometry.switch.track_height = 22.0;
        custom.geometry.switch.label_gap = 10.0;

        for (theme, side) in [(product, LabelSide::Trailing), (custom, LabelSide::Leading)] {
            let callbacks = Rc::new(Cell::new(0));
            let callback_count = callbacks.clone();
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    Switch::new()
                        .with_label("Dark")
                        .with_label_side(side)
                        .on_toggle_changed(move |_| callback_count.set(callback_count.get() + 1)),
                ),
                None,
                0,
            );
            let widget_id = tree.node(root).unwrap().id;
            let constraints = Constraints::new(0.0, 300.0, 0.0, 100.0);
            let mut text = FontManagerTextEngine::new();
            let icons = IconRegistry::new(&[]);
            let mut harness = RetainedSceneTestHarness::new();
            harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
            let owner_rect = tree.get_rect(root).unwrap();
            let mut off_geometry = None;
            let mut off_fill: Option<RectF> = None;

            let geom = &theme.geometry.switch;
            let font_size = theme.typography.font_size;
            let label_run = text.shape("Dark", font_size);
            let metrics = text.font_metrics(font_size);
            let (track_x, label_x) = match side {
                LabelSide::Leading => (owner_rect.x + label_run.width + geom.label_gap, owner_rect.x),
                LabelSide::Trailing => (owner_rect.x, owner_rect.x + geom.track_width + geom.label_gap),
            };
            let track_y = owner_rect.y + (owner_rect.height - geom.track_height) * 0.5;
            // This existing retained fixture has no custom target and uses scale 1.0.
            let scale = 1.0;
            let one_px = 1.0 / scale;
            let left = snap_to_physical(track_x, scale);
            let top = snap_to_physical(track_y, scale);
            let right = snap_to_physical(track_x + geom.track_width, scale);
            let bottom = snap_to_physical(track_y + geom.track_height, scale);
            let expected_track = RectF::new(left, top, right - left, bottom - top);
            let expected_edges = [
                RectF::new(left, top, right - left, one_px),
                RectF::new(left, top + one_px, one_px, bottom - top - 2.0 * one_px),
                RectF::new(left, bottom - one_px, right - left, one_px),
                RectF::new(right - one_px, top + one_px, one_px, bottom - top - 2.0 * one_px),
            ];
            let expected_label_y = owner_rect.y
                + compute_control_text_baseline_y(owner_rect.height, metrics.ascent, metrics.descent, theme.typography.baseline_offset)
                - metrics.ascent;

            for on in [false, true] {
                if on {
                    let switch = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<Switch>().unwrap();
                    assert_eq!(switch.on_semantic_event(SwitchEvent::Activate), Some(true));
                }
                let switch = tree.node(root).unwrap().widget.as_any().downcast_ref::<Switch>().unwrap();
                let before = (switch.id, switch.state.clone(), switch.layout_bounds, switch.label.clone());
                let calls_before = callbacks.get();
                tree.mark_paint_dirty(root);
                let frame = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
                assert!(frame.scene_built);
                let switch = tree.node(root).unwrap().widget.as_any().downcast_ref::<Switch>().unwrap();
                assert_eq!((switch.id, switch.state.clone(), switch.layout_bounds, switch.label.clone()), before);
                assert_eq!(switch.is_on(), on);
                assert_eq!(callbacks.get(), calls_before);
                assert_eq!(tree.node(root).unwrap().id, widget_id);
                assert_eq!(tree.get_rect(root), Some(owner_rect));
                assert_eq!(switch.layout_bounds, Size::new(owner_rect.width, owner_rect.height));
                assert!(tree.children(root).is_empty());

                let nodes = harness.local_fragment(widget_id).unwrap();
                let (track_index, track) = nodes
                    .iter()
                    .enumerate()
                    .find_map(|(i, node)| match node {
                        SceneNode::Rect(track) if track.z_index == LAYER_CONTENT => Some((i, track)),
                        _ => None,
                    })
                    .unwrap();
                let edges: Vec<_> = nodes
                    .iter()
                    .enumerate()
                    .filter_map(|(i, node)| match node {
                        SceneNode::Rect(edge) if edge.z_index == LAYER_CONTENT + 1 => Some((i, edge)),
                        _ => None,
                    })
                    .collect();
                let (thumb_index, thumb) = nodes
                    .iter()
                    .enumerate()
                    .find_map(|(i, node)| match node {
                        SceneNode::Rect(thumb) if thumb.z_index == LAYER_CONTENT + 2 => Some((i, thumb)),
                        _ => None,
                    })
                    .unwrap();
                let (label_index, label) = nodes
                    .iter()
                    .enumerate()
                    .find_map(|(i, node)| match node {
                        SceneNode::Text(label) if label.text == "Dark" => Some((i, label)),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(track.rect, expected_track);
                assert_eq!(track.rect.y + track.rect.height * 0.5, top + (bottom - top) * 0.5);
                let half_width = geom.track_width * 0.5;
                let fill_x = track_x + if on { half_width } else { 0.0 };
                let expected_fill = RectF::new(
                    snap_to_physical(fill_x, scale),
                    top,
                    snap_to_physical(fill_x + half_width, scale) - snap_to_physical(fill_x, scale),
                    bottom - top,
                );
                assert_eq!(thumb.rect, expected_fill);
                assert_eq!(thumb.rect.y, track.rect.y);
                assert_eq!(thumb.rect.height, track.rect.height);
                if on {
                    assert_eq!(thumb.rect.x + thumb.rect.width, right);
                } else {
                    assert_eq!(thumb.rect.x, left);
                }
                assert_eq!(edges.len(), expected_edges.len());
                for ((edge_index, edge), expected) in edges.iter().zip(expected_edges) {
                    assert_eq!(edge.rect, expected);
                    assert!(track_index < *edge_index && *edge_index < thumb_index);
                    assert!(track.z_index < edge.z_index && edge.z_index < thumb.z_index);
                }
                assert!(thumb_index < label_index && thumb.z_index < label.z_index);
                assert_eq!(label.z_index, LAYER_CONTENT + 3);
                assert_eq!(label.position.x, label_x);
                assert_eq!(label.position.y, expected_label_y);
                assert_eq!(label.font_size, font_size);
                if side == LabelSide::Leading {
                    assert_eq!(label.position.x, owner_rect.x);
                    assert!(label.position.x < track.rect.x);
                } else {
                    assert_eq!(label.position.x, owner_rect.x + geom.track_width + geom.label_gap);
                }
                let geometry = (track.rect, label.position, label.font_size, label.text.clone());
                if on {
                    assert_eq!(Some(geometry), off_geometry);
                    let off = off_fill.unwrap();
                    assert!(thumb.rect.x > off.x);
                    assert_eq!(thumb.rect.x - off.x, snap_to_physical(track_x + half_width, scale) - snap_to_physical(track_x, scale));
                } else {
                    off_geometry = Some(geometry);
                    off_fill = Some(thumb.rect);
                }
            }
        }
    }
}
