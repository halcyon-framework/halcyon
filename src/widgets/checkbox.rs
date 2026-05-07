// SPEC-HAL-111 Checkbox Widget
// SPEC-HAL-208: Integrated label support — label is owned, not a child widget.
// Core reducer + widget shell + input mapping + action emission.

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEvent, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;

// ============================================================================
// Core Reducer (SPEC-HAL-111 Stage 7 + Stage 8)
// ============================================================================

/// Checkbox state vector (SPEC-HAL-111 Stage 1)
#[derive(Clone, Debug, PartialEq)]
pub struct CheckboxState {
    pub checked: bool,
    pub disabled: bool,
    pub focused: bool,
    pub active: bool,
}

/// Semantic events (SPEC-HAL-111 Stage 2) — CLOSED
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CheckboxEvent {
    Activate,
    Cancel,
    FocusGain,
    FocusLoss,
}

/// Pure reducer implementing SPEC-HAL-111 Stage 7 + Stage 8.
///
/// Mutates `state` synchronously.
/// Returns `Some(new_checked)` only when `Activate` toggles `checked`.
/// Returns `None` otherwise.
pub fn reduce_checkbox(state: &mut CheckboxState, event: CheckboxEvent) -> Option<bool> {
    // INV-D1: Disabled means inert — all events are no-ops
    if state.disabled {
        return None;
    }

    match event {
        CheckboxEvent::Activate => {
            // Stage 7: Activate toggles checked, clears active
            state.checked = !state.checked;
            state.active = false;
            // Stage 8: Emit ToggleChanged only when checked changes (it always does here)
            Some(state.checked)
        }
        CheckboxEvent::Cancel => {
            // Stage 7: Cancel clears active, never toggles
            state.active = false;
            None
        }
        CheckboxEvent::FocusGain => {
            // Stage 7: FocusGain sets focused = true
            state.focused = true;
            None
        }
        CheckboxEvent::FocusLoss => {
            // Stage 7: FocusLoss sets focused = false, clears active
            state.focused = false;
            state.active = false;
            None
        }
    }
}

// ============================================================================
// Widget Shell (SPEC-HAL-111 + SPEC-HAL-208)
// ============================================================================

impl Default for CheckboxState {
    fn default() -> Self {
        Self {
            checked: false,
            disabled: false,
            focused: false,
            active: false,
        }
    }
}

/// Checkbox widget wrapping the pure reducer.
/// Includes input mapping (pointer/keyboard) and action emission.
///
/// SPEC-HAL-208: Owns its label directly. The label is not a child widget,
/// not a sibling, not externally composed. Text is rendered by this control.
pub struct Checkbox {
    id: WidgetInternalId,
    state: CheckboxState,
    /// SPEC-HAL-208 INV-A1: Owned label text. None = indicator-only (legacy).
    label: Option<String>,
    /// Callback invoked when checked state changes.
    /// Called only when reducer returns Some(new_checked).
    on_toggle_changed: Option<Box<dyn FnMut(bool)>>,
    /// SPEC-HAL-207: Binding key + writer for change store emission.
    binding: Option<(BindingKey, ChangeWriter)>,
    /// SPEC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,
    hover_t: Cell<f32>,
    hover_anim: Cell<Option<TransitionHandle>>,
    focus_t: Cell<f32>,
    focus_anim: Cell<Option<TransitionHandle>>,
}

impl Checkbox {
    /// Create a new unchecked, enabled checkbox.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: CheckboxState::default(),
            label: None,
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// Create a checkbox with initial checked state.
    pub fn checked(checked: bool) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: CheckboxState {
                checked,
                ..Default::default()
            },
            label: None,
            on_toggle_changed: None,
            binding: None,
            layout_bounds: Size::zero(),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// SPEC-HAL-208: Create a checkbox with an integrated label (builder pattern).
    ///
    /// The label is owned by this widget — not a child, not a sibling.
    /// Clicking anywhere on the label toggles the checkbox.
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// SPEC-HAL-208: Set or replace the label via mutable reference.
    pub fn set_label(&mut self, text: impl Into<String>) {
        self.label = Some(text.into());
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Get current checked state.
    pub fn is_checked(&self) -> bool {
        self.state.checked
    }

    /// Get current disabled state.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Get current focused state.
    pub fn is_focused(&self) -> bool {
        self.state.focused
    }

    /// Set the toggle changed callback (builder pattern).
    pub fn on_toggle_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
        self
    }

    /// Set callback via mutable reference (for testing).
    pub fn set_on_toggle_changed<F>(&mut self, callback: F)
    where
        F: FnMut(bool) + 'static,
    {
        self.on_toggle_changed = Some(Box::new(callback));
    }

    /// SPEC-HAL-207: Configure binding for change store emission.
    ///
    /// On state change, emits the new checked value into the change store.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Process a semantic event through the reducer.
    ///
    /// Returns `Some(new_checked)` only when `Activate` toggles `checked`.
    /// Invokes `on_toggle_changed` callback when checked changes.
    /// SPEC-HAL-207: Emits into change store when binding is configured.
    pub fn on_semantic_event(&mut self, event: CheckboxEvent) -> Option<bool> {
        let result = reduce_checkbox(&mut self.state, event);

        // Emit action only when checked actually changed
        if let Some(new_checked) = result {
            if let Some(callback) = &mut self.on_toggle_changed {
                callback(new_checked);
            }
            // SPEC-HAL-207: Emit into change store
            if let Some((key, writer)) = &self.binding {
                writer.set_bool(*key, new_checked);
            }
        }

        result
    }

    /// Get immutable reference to state (for testing).
    pub fn state(&self) -> &CheckboxState {
        &self.state
    }

    // ========================================================================
    // Input Mapping
    // ========================================================================

    /// Handle an input event and translate to semantic events.
    ///
    /// Returns true if the event was handled.
    pub fn handle_event(&mut self, event: &Event, rect: RectF) -> bool {
        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(ptr) => self.handle_pointer(ptr, rect),
            Event::Key(key) => self.handle_keyboard(key),
            _ => false,
        }
    }

    /// Handle pointer events.
    fn handle_pointer(&mut self, event: &PointerEvent, rect: RectF) -> bool {
        // Hit test: check if pointer is within bounds
        let x = event.local_pos.0;
        let y = event.local_pos.1;
        let in_bounds =
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;

        match event.kind {
            PointerEventKind::Down => {
                if in_bounds {
                    self.on_semantic_event(CheckboxEvent::FocusGain);
                    self.state.active = true; // Set active for visual feedback
                    true
                } else {
                    false
                }
            }
            PointerEventKind::Up => {
                if self.state.active && in_bounds {
                    self.on_semantic_event(CheckboxEvent::Activate);
                    true
                } else if self.state.active {
                    // Pointer up outside bounds = cancel
                    self.on_semantic_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Handle keyboard events.
    fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        match event.key_code {
            KeyCode::Space | KeyCode::Enter => {
                if self.state.focused {
                    self.on_semantic_event(CheckboxEvent::Activate);
                    true
                } else {
                    false
                }
            }
            KeyCode::Escape => {
                if self.state.active {
                    self.on_semantic_event(CheckboxEvent::Cancel);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

impl Default for Checkbox {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for Checkbox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Checkbox {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.checkbox;
        let indicator_size = geom.size;

        // SPEC-HAL-208 INV-B1: Width and height account for indicator + gap + label
        let (width, height) = if let Some(label_text) = &self.label {
            let font_size = cx.theme.typography.font_size;
            let (text_width, _) = cx.text_engine.measure(label_text, font_size);
            let metrics = cx.text_engine.font_metrics(font_size);
            // INV-B2: Height = max(indicator, label line height)
            let label_height = metrics.ascent + metrics.descent;
            let h = indicator_size.max(label_height);
            // Width = indicator + gap + text (clamped to constraints)
            let w = (indicator_size + geom.label_gap + text_width).min(constraints.max_width);
            (w, h)
        } else {
            // No label: indicator-only (legacy behavior)
            (constraints.max_width, indicator_size)
        };

        let height = height.clamp(constraints.min_height, constraints.max_height);
        self.layout_bounds = Size::new(width, height);
        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Consume hover and focus animations
        {
            let _allow = crate::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.hover_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.hover_t.set(value);
                } else {
                    self.hover_anim.set(None);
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
        let geom = &theme.geometry.checkbox;

        // Checkbox box is square, centered vertically in rect.
        // SPEC-HAL-093 v3: derived rect — snap so the 1px border is consistent.
        let box_size = geom.size;
        let box_y = rect.y + (rect.height - box_size) * geom.checkmark_leg_ratio;
        let box_rect = RectF::new(rect.x, box_y, box_size, box_size);

        // Colors based on state — checked fills with accent color
        let (bg_color, border_color) = if self.state.disabled {
            if self.state.checked {
                (theme.colors.borders.default, theme.colors.borders.default)
            } else {
                (theme.colors.surfaces.content, theme.colors.borders.default)
            }
        } else if self.state.checked {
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

        let _ = border_color; // hover-tinted border replaced by sculpted edges

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel border thickness regardless of DPI.
        let scale = cx.scale_factor;
        let one_px = cx.one_px();
        let bx = crate::core::math::snap_to_physical(box_rect.x, scale);
        let by = crate::core::math::snap_to_physical(box_rect.y, scale);
        let br = crate::core::math::snap_to_physical(box_rect.x + box_rect.width, scale);
        let bb = crate::core::math::snap_to_physical(box_rect.y + box_rect.height, scale);
        let bw = br - bx;
        let bh = bb - by;
        let snapped_box = RectF::new(bx, by, bw, bh);

        // SPEC-HAL-093 v3: Sunken sculpted border for checkbox (input control)
        // Background fill
        cx.scene.push_rect(snapped_box, bg_color, 2, cx.scene_key);

        // Sunken border: shadow top-left, highlight bottom-right
        let (shadow, highlight) = (
            cx.theme.colors.borders.shadow,
            cx.theme.colors.borders.highlight,
        );

        // Top edge (shadow — sunken)
        cx.scene
            .push_rect(RectF::new(bx, by, bw, one_px), shadow, 3, None);
        // Left edge (shadow — sunken)
        cx.scene.push_rect(
            RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px),
            shadow,
            3,
            None,
        );
        // Bottom edge (highlight — sunken)
        cx.scene
            .push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, 3, None);
        // Right edge (highlight — sunken)
        cx.scene.push_rect(
            RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px),
            highlight,
            3,
            None,
        );

        // Focus: thickened dark border (replaces colored ring)
        let focus_alpha = self.focus_t.get();
        if focus_alpha > 0.001 {
            let focus_color = cx.theme.colors.borders.strong.with_alpha(focus_alpha);
            let two_px = 2.0 * one_px;
            cx.scene.push_rect(
                RectF::new(bx - one_px, by - one_px, bw + 2.0 * one_px, two_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(bx - one_px, by - one_px, two_px, bh + 2.0 * one_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(bx - one_px, bb - one_px, bw + 2.0 * one_px, two_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
            cx.scene.push_rect(
                RectF::new(br - one_px, by - one_px, two_px, bh + 2.0 * one_px),
                focus_color,
                crate::core::paint::LAYER_FOCUS,
                None,
            );
        }

        // Draw white indicator mark when checked (centered dash on accent background)
        if self.state.checked {
            let mark_color = if self.state.disabled {
                theme.colors.surfaces.content
            } else {
                crate::core::paint::Color::from_srgb(1.0, 1.0, 1.0, 1.0)
            };

            // Centered filled square — unambiguous "checked" indicator
            let dot_size = box_size * 0.4;
            let dot_x = box_rect.x + (box_size - dot_size) * 0.5;
            let dot_y = box_rect.y + (box_size - dot_size) * 0.5;
            let dot_rect = RectF::new(dot_x, dot_y, dot_size, dot_size);

            // Path pipeline (radius > 0) to maintain z-order with rounded background
            cx.scene.push_rounded_rect(
                dot_rect,
                mark_color,
                crate::core::paint::RoundedCorners::uniform(1.0),
                4,
                None,
            );
        }

        // SPEC-HAL-208 INV-C1: Paint label text after indicator
        if let Some(label_text) = &self.label {
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);

            // Label X = indicator right edge + gap
            let label_x = rect.x + box_size + geom.label_gap;

            // SPEC-HAL-092/208 INV-B3: Baseline-aligned label text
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
        // Checkbox is hit-testable for input mapping
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        if self.state.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                // SPEC-HAL-208 INV-D1: Hit test uses full layout bounds (indicator + label)
                let (local_x, local_y) = pe.local_pos;
                let inside = local_x >= 0.0
                    && local_x <= self.layout_bounds.width
                    && local_y >= 0.0
                    && local_y <= self.layout_bounds.height;

                match pe.kind {
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if inside {
                            self.on_semantic_event(CheckboxEvent::FocusGain);
                            self.state.active = true;
                            cx.capture_pointer(PointerButton::Primary);
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        // Only react to primary (left) button
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.state.active && inside {
                            self.on_semantic_event(CheckboxEvent::Activate);
                            true
                        } else if self.state.active {
                            self.on_semantic_event(CheckboxEvent::Cancel);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Space | KeyCode::Enter => {
                    if self.state.focused {
                        self.on_semantic_event(CheckboxEvent::Activate);
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Escape => {
                    if self.state.active {
                        self.on_semantic_event(CheckboxEvent::Cancel);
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
        self.on_semantic_event(CheckboxEvent::FocusGain);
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
        self.on_semantic_event(CheckboxEvent::FocusLoss);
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

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(CheckboxEvent::Activate);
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
        self.focus_t.set(0.0);
        self.focus_anim.set(None);
    }

    fn debug_type_name(&self) -> &'static str {
        "Checkbox"
    }
}
