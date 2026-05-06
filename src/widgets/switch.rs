// SPEC-HAL-209: Switch / Toggle Widget
// SPEC-HAL-208: Integrated label support — label is owned, not a child widget.
// Semantic sibling of Checkbox. Binary state, continuous visual affordance (track + thumb).

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, RoundedCorners};
use crate::core::style::{BorderStyle, DecorationStack, DecorationState, FocusStyle};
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
pub struct Switch {
    id: WidgetInternalId,
    state: SwitchState,
    /// SPEC-HAL-208 INV-A3: Owned label text. None = track-only.
    label: Option<String>,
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
        let track_height = geom.track_height;
        let track_width = geom.track_width;

        // SPEC-HAL-209 INV-C1: Layout accounts for track + label gap + label text
        let (width, height) = if let Some(label_text) = &self.label {
            let font_size = cx.theme.typography.font_size;
            let (text_width, _) = cx.text_engine.measure(label_text, font_size);
            let metrics = cx.text_engine.font_metrics(font_size);
            let label_height = metrics.ascent + metrics.descent;
            let h = track_height.max(label_height);
            let w = (track_width + geom.label_gap + text_width).min(constraints.max_width);
            (w, h)
        } else {
            (track_width.min(constraints.max_width), track_height)
        };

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
        let track_radius = track_height * 0.5;

        // Track centered vertically in rect
        let track_y = rect.y + (rect.height - track_height) * 0.5;
        let track_rect = RectF::new(rect.x, track_y, track_width, track_height);

        // Track colors
        let (track_bg, track_border) = if self.state.disabled {
            if self.state.on {
                (theme.colors.borders.default, theme.colors.borders.default)
            } else {
                (theme.colors.surfaces.content, theme.colors.borders.default)
            }
        } else if self.state.on {
            (theme.colors.accents.primary, theme.colors.accents.primary)
        } else if self.state.active {
            (theme.colors.surfaces.level3, theme.colors.borders.focus)
        } else {
            let hover_border = theme
                .colors
                .borders
                .default
                .lerp(theme.colors.borders.focus, self.hover_t.get());
            (theme.colors.surfaces.content, hover_border)
        };

        // Build track decoration
        let stack = DecorationStack::background(track_bg, track_radius).with_border(
            BorderStyle::new(geom.border_thickness, track_border, track_radius),
        );

        // Focus ring on track when focused
        let focused_and_enabled = self.state.focused && !self.state.disabled;
        let stack = stack.with_focus(FocusStyle::shadow_ring(
            theme.focus_ring.spread,
            theme.focus_ring.softness,
            theme
                .colors
                .borders
                .focus
                .with_alpha(theme.focus_ring.alpha),
            track_radius,
        ));
        let deco_state = DecorationState {
            focused: false,
            focus_t: if focused_and_enabled {
                self.focus_t.get()
            } else {
                0.0
            },
            hover_t: 0.0,
            draw_hover: false,
        };
        stack.paint(cx.scene, track_rect, deco_state, 2);

        // Thumb — position interpolated via toggle_t
        let thumb_diameter = geom.thumb_diameter;
        let thumb_inset = geom.thumb_inset;
        let thumb_travel = track_width - thumb_diameter - thumb_inset * 2.0;
        let t = self.toggle_t.get();
        let thumb_x = track_rect.x + thumb_inset + thumb_travel * t;
        let thumb_y = track_rect.y + (track_height - thumb_diameter) * 0.5;
        let thumb_rect = RectF::new(thumb_x, thumb_y, thumb_diameter, thumb_diameter);
        let thumb_radius = thumb_diameter * 0.5;

        let thumb_color = if self.state.disabled {
            theme.colors.typography.muted
        } else if self.state.on {
            Color::from_srgb(1.0, 1.0, 1.0, 1.0)
        } else {
            theme.colors.borders.default
        };

        // Path pipeline (radius > 0) for correct z-ordering
        cx.scene.push_rounded_rect(
            thumb_rect,
            thumb_color,
            RoundedCorners::uniform(thumb_radius),
            4,
            None,
        );

        // SPEC-HAL-208 INV-C2: Paint label text after track
        if let Some(label_text) = &self.label {
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);

            let label_x = rect.x + track_width + geom.label_gap;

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
            cx.text_engine
                .draw(&run, label_x, label_y, text_color, cx.scene);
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
                            self.state.active = true;
                            cx.capture_pointer(PointerButton::Primary);
                            true
                        } else {
                            false
                        }
                    }
                    // SPEC-HAL-209 INV-B1: Commit only on pointer release inside bounds
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.state.active && inside {
                            let result = self.on_semantic_event(SwitchEvent::Activate);
                            if let Some(new_on) = result {
                                let target = if new_on { 1.0 } else { 0.0 };
                                let anim = Animation {
                                    from: self.toggle_t.get(),
                                    to: target,
                                    duration: 0.10,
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
                        } else if self.state.active {
                            self.on_semantic_event(SwitchEvent::Cancel);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            // SPEC-HAL-209 INV-B3: Keyboard parity
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Space | KeyCode::Enter => {
                    if self.state.focused {
                        let result = self.on_semantic_event(SwitchEvent::Activate);
                        if let Some(new_on) = result {
                            let target = if new_on { 1.0 } else { 0.0 };
                            let anim = Animation {
                                from: self.toggle_t.get(),
                                to: target,
                                duration: 0.10,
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
            let anim = Animation {
                from: self.toggle_t.get(),
                to: target,
                duration: 0.10,
                easing: Easing::EaseOut,
            };
            if let Some(handle) = cx.start_animation(anim) {
                self.toggle_anim.set(Some(handle));
            } else {
                self.toggle_t.set(target);
                self.toggle_anim.set(None);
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
