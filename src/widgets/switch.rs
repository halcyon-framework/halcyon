// SPEC-HAL-209: Switch / Toggle Widget
// SPEC-HAL-208: Integrated label support — label is owned, not a child widget.
// Semantic sibling of Checkbox. Binary state, continuous visual affordance (track + thumb).

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size, snap_to_physical};
use crate::core::paint::LAYER_CONTENT;
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;

// ============================================================================
// State & Events (SPEC-HAL-209 INV-A1: Binary State Only)
// ============================================================================

/// Switch state vector. Mirrors CheckboxState semantics exactly.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchState {
    pub on: bool,
    pub disabled: bool,
    pub focused: bool,
    pub active: bool,
}

impl Default for SwitchState {
    fn default() -> Self {
        Self {
            on: false,
            disabled: false,
            focused: false,
            active: false,
        }
    }
}

/// Semantic events — closed set, identical to Checkbox semantics.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SwitchEvent {
    Activate,
    Cancel,
    FocusGain,
    FocusLoss,
}

/// Pure reducer for Switch state.
///
/// Mutates `state` synchronously.
/// Returns `Some(new_on)` only when `Activate` toggles `on`.
/// Returns `None` otherwise.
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

/// Switch / Toggle widget.
///
/// Binary state with continuous visual affordance (track + thumb).
/// Semantically identical to Checkbox — different visual language only.
///
/// SPEC-HAL-208 INV-A3: Label is owned directly by this widget.
/// SPEC-HAL-209 INV-B1: State changes only on explicit commit (pointer release / keyboard).
/// SPEC-HAL-208A: which side of the indicator the owned label occupies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LabelSide {
    /// Label before the indicator in flow order (left in LTR).
    Leading,
    /// Label after the indicator in flow order (right in LTR). Default.
    #[default]
    Trailing,
}

pub struct Switch {
    id: WidgetInternalId,
    state: SwitchState,
    /// SPEC-HAL-208 INV-A3: Owned label text. None = track-only.
    label: Option<String>,
    /// SPEC-HAL-208A INV-H1: which side of the track the label occupies.
    label_side: LabelSide,
    /// Callback invoked when on/off state changes.
    on_toggle_changed: Option<Box<dyn FnMut(bool)>>,
    /// SPEC-HAL-207: Binding key + writer for change store emission.
    binding: Option<(BindingKey, ChangeWriter)>,
    /// Layout-computed bounds for hit-testing.
    layout_bounds: Size,
    hover_t: Cell<f32>,
    hover_anim: Cell<Option<TransitionHandle>>,
    toggle_t: Cell<f32>,
    toggle_anim: Cell<Option<TransitionHandle>>,
    focus_t: Cell<f32>,
    focus_anim: Cell<Option<TransitionHandle>>,
}

impl Switch {
    /// Create a new switch in the off state.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: SwitchState::default(),
            label: None,
            label_side: LabelSide::default(),
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            toggle_t: Cell::new(0.0),
            toggle_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// Create a switch with initial on/off state.
    pub fn on(on: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: SwitchState {
                on,
                ..Default::default()
            },
            label: None,
            label_side: LabelSide::default(),
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            toggle_t: Cell::new(if on { 1.0 } else { 0.0 }),
            toggle_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// SPEC-HAL-208: Set label (builder pattern).
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// SPEC-HAL-208: Set or replace label via mutable reference.
    pub fn set_label(&mut self, text: impl Into<String>) {
        self.label = Some(text.into());
    }

    /// SPEC-HAL-208A: Set label side (builder pattern). Default is Trailing.
    pub fn with_label_side(mut self, side: LabelSide) -> Self {
        self.label_side = side;
        self
    }

    /// SPEC-HAL-208A: Set label side via mutable reference.
    pub fn set_label_side(&mut self, side: LabelSide) {
        self.label_side = side;
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Get current on/off state.
    pub fn is_on(&self) -> bool {
        self.state.on
    }

    /// Get current disabled state.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Set the toggle changed callback (builder pattern).
    pub fn on_toggle_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
        self
    }

    /// Set callback via mutable reference.
    pub fn set_on_toggle_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
    }

    /// SPEC-HAL-207 INV-F1: Configure binding for change store emission.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Process a semantic event through the reducer.
    ///
    /// Returns `Some(new_on)` only when `Activate` toggles state.
    /// Invokes callback and emits binding when state changes.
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

    /// Get immutable reference to state.
    pub fn state(&self) -> &SwitchState {
        &self.state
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
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.switch;
        let track_width = geom.track_width;

        // SPEC-HAL-209 INV-C1: Layout accounts for track + label gap + label text
        let width = if let Some(label_text) = &self.label {
            let font_size = cx.theme.typography.font_size;
            let (text_width, _) = cx.text_engine.measure(label_text, font_size);
            (track_width + geom.label_gap + text_width).min(constraints.max_width)
        } else {
            track_width.min(constraints.max_width)
        };

        // Height = control_height for consistent alignment with TextField/SpinBox/etc.
        let height = cx.theme.geometry.text_field.height;
        let height = height.clamp(constraints.min_height, constraints.max_height);
        self.layout_bounds = Size::new(width, height);
        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume hover and toggle animations
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.hover_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.hover_t.set(value);
                } else {
                    self.hover_anim.set(None);
                }
            }
            if let Some(handle) = self.toggle_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.toggle_t.set(value);
                } else {
                    self.toggle_anim.set(None);
                }
            } else {
                self.toggle_t.set(if self.state.on { 1.0 } else { 0.0 });
            }
            if let Some(handle) = self.focus_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.focus_t.set(value);
                } else {
                    self.focus_anim.set(None);
                }
            }
        }

        let theme = cx.theme;
        let geom = &theme.geometry.switch;

        let track_width = geom.track_width;
        let track_height = geom.track_height;

        // SPEC-HAL-208A INV-H1/H4: shape the owned label once; its width sets the
        // leading offset. Trailing (default) keeps the track at rect.x, so the
        // reported width stays side-symmetric and layout is unchanged. label_x is
        // meaningful only when a label exists.
        let label_font_size = theme.typography.font_size;
        let label_run = self
            .label
            .as_ref()
            .map(|t| cx.text_engine.shape(t, label_font_size));
        let (track_x, label_x) = match (&label_run, self.label_side) {
            (Some(run), LabelSide::Leading) => (rect.x + run.width + geom.label_gap, rect.x),
            (Some(_), LabelSide::Trailing) => (rect.x, rect.x + track_width + geom.label_gap),
            (None, _) => (rect.x, rect.x),
        };

        // Track centered vertically in rect
        let track_y = rect.y + (rect.height - track_height) * 0.5;

        let hover_t = if self.state.disabled {
            0.0
        } else {
            self.hover_t.get()
        };

        // Track colors. Hover lifts the recessed track without changing the
        // binary state signal, which stays on the thumb.
        let track_bg = theme
            .colors
            .surfaces
            .content
            .lerp(theme.colors.surfaces.level2, hover_t);

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel sunken sculpted border (input control).
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = snap_to_physical(track_x, scale);
        let by = snap_to_physical(track_y, scale);
        let br = snap_to_physical(track_x + track_width, scale);
        let bb = snap_to_physical(track_y + track_height, scale);
        let bw = br - bx;
        let bh = bb - by;
        let snapped_track = RectF::new(bx, by, bw, bh);

        // Background fill
        cx.scene.push_rect(snapped_track, track_bg, 2, cx.scene_key);

        // Sunken border: shadow top-left, highlight bottom-right
        let shadow = theme.colors.borders.shadow;
        let highlight = theme.colors.borders.highlight;
        cx.scene
            .push_rect(RectF::new(bx, by, bw, one_px), shadow, 3, None);
        cx.scene.push_rect(
            RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px),
            shadow,
            3,
            None,
        );
        cx.scene
            .push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, 3, None);
        cx.scene.push_rect(
            RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px),
            highlight,
            3,
            None,
        );

        // SPEC-HAL-093 v3: Focus = thickened dark border (2 physical px)
        let focused_and_enabled = self.state.focused && !self.state.disabled;
        let focus_alpha = if focused_and_enabled {
            self.focus_t.get()
        } else {
            0.0
        };
        if focus_alpha > 0.001 {
            let focus_color = theme.colors.borders.strong.with_alpha(focus_alpha);
            let two_px = 2.0 * one_px;
            cx.scene.push_rect(
                RectF::new(bx, by, bw, two_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(bx, by, two_px, bh),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(bx, bb - two_px, bw, two_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(br - two_px, by, two_px, bh),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
        }

        // Thumb — moveable half-width rectangle, slides via toggle_t.
        let t = self.toggle_t.get();
        let thumb_width = track_width / 2.0;
        let thumb_height = track_height;
        let thumb_travel = track_width - thumb_width;
        let thumb_x_logical = track_x + thumb_travel * t;
        let thumb_y_logical = track_y;

        let thumb_x_snapped = snap_to_physical(thumb_x_logical, scale);
        let thumb_y_snapped = snap_to_physical(thumb_y_logical, scale);
        let thumb_w_snapped =
            snap_to_physical(thumb_x_logical + thumb_width, scale) - thumb_x_snapped;
        let thumb_h_snapped =
            snap_to_physical(thumb_y_logical + thumb_height, scale) - thumb_y_snapped;

        let thumb_rect = RectF::new(
            thumb_x_snapped,
            thumb_y_snapped,
            thumb_w_snapped,
            thumb_h_snapped,
        );

        let thumb_color = if self.state.disabled {
            theme.colors.typography.muted
        } else if self.state.on {
            theme
                .colors
                .accents
                .primary
                .lerp(theme.colors.accents.hover, hover_t)
        } else {
            theme
                .colors
                .borders
                .strong
                .lerp(theme.colors.controls.border_hover, hover_t)
        };

        cx.scene.push_rect(thumb_rect, thumb_color, 4, cx.scene_key);

        // SPEC-HAL-208/208A INV-C1/H4: paint label after track (paint order is
        // side-independent). Position (label_x) is computed above per side.
        if let Some(run) = &label_run {
            let font_size = label_font_size;

            // SPEC-HAL-092/208: Baseline-aligned label text
            let metrics = cx.text_engine.font_metrics(font_size);
            let baseline_y = rect.y
                + compute_control_text_baseline_y(
                    rect.height,
                    metrics.ascent,
                    metrics.descent,
                    theme.typography.baseline_offset,
                );
            let label_y = baseline_y - metrics.ascent;

            let text_color = if self.state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.typography.primary
            };
            cx.text_engine.draw(
                run,
                label_x,
                label_y,
                text_color,
                LAYER_CONTENT + 2,
                cx.scene,
            );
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
                // SPEC-HAL-209 INV-C3: Full-area hit testing (track + label)
                let (local_x, local_y) = pe.local_pos;
                let inside = local_x >= 0.0
                    && local_x <= self.layout_bounds.width
                    && local_y >= 0.0
                    && local_y <= self.layout_bounds.height;

                match pe.kind {
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if inside {
                            self.on_semantic_event(SwitchEvent::FocusGain);
                            // Toggle immediately on press — no PointerUp delay.
                            let result = self.on_semantic_event(SwitchEvent::Activate);
                            if let Some(new_on) = result {
                                let target = if new_on { 1.0 } else { 0.0 };
                                // Cancel previous animation if still running
                                if let Some(old) = self.toggle_anim.get() {
                                    cx.cancel_animation(old);
                                }
                                let anim = Animation {
                                    from: self.toggle_t.get(),
                                    to: target,
                                    duration: 0.15,
                                    easing: Easing::EaseOut,
                                };
                                if let Some(handle) = cx.start_animation(anim) {
                                    self.toggle_anim.set(Some(handle));
                                } else {
                                    self.toggle_t.set(target);
                                    self.toggle_anim.set(None);
                                }
                            }
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => false,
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

    fn needs_animation(&self) -> bool {
        self.hover_anim.get().is_some()
            || self.toggle_anim.get().is_some()
            || self.focus_anim.get().is_some()
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.on_semantic_event(SwitchEvent::FocusGain);
        let anim = Animation {
            from: self.focus_t.get(),
            to: 1.0,
            duration: 0.08,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(1.0);
            self.focus_anim.set(None);
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.on_semantic_event(SwitchEvent::FocusLoss);
        let anim = Animation {
            from: self.focus_t.get(),
            to: 0.0,
            duration: 0.08,
            easing: Easing::EaseIn,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.focus_anim.set(Some(handle));
        } else {
            self.focus_t.set(0.0);
            self.focus_anim.set(None);
        }
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        let result = self.on_semantic_event(SwitchEvent::Activate);
        if let Some(new_on) = result {
            let target = if new_on { 1.0 } else { 0.0 };
            if let Some(old) = self.toggle_anim.get() {
                cx.cancel_animation(old);
            }
            let anim = Animation {
                from: self.toggle_t.get(),
                to: target,
                duration: 0.15,
                easing: Easing::EaseOut,
            };
            if let Some(handle) = cx.start_animation(anim) {
                self.toggle_anim.set(Some(handle));
            } else {
                self.toggle_t.set(target);
                self.toggle_anim.set(None);
                cx.invalidate_paint();
            }
        }
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        if self.state.disabled {
            return;
        }
        let anim = Animation {
            from: self.hover_t.get(),
            to: 1.0,
            duration: 0.08,
            easing: Easing::EaseOut,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.hover_anim.set(Some(handle));
        } else {
            self.hover_t.set(1.0);
            self.hover_anim.set(None);
        }
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        let anim = Animation {
            from: self.hover_t.get(),
            to: 0.0,
            duration: 0.08,
            easing: Easing::EaseIn,
        };
        if let Some(handle) = cx.start_animation(anim) {
            self.hover_anim.set(Some(handle));
        } else {
            self.hover_t.set(0.0);
            self.hover_anim.set(None);
        }
    }

    fn on_mount(&mut self) {
        self.hover_t.set(0.0);
        self.hover_anim.set(None);
        self.toggle_t.set(if self.state.on { 1.0 } else { 0.0 });
        self.toggle_anim.set(None);
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }

    fn debug_type_name(&self) -> &'static str {
        "Switch"
    }
}
