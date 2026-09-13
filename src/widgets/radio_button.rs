// SPEC-HAL-131 Stage 1: RadioButton Projection Widget
// SPEC-HAL-208: Integrated label support — label is owned, not a child widget.
// Pure stateless view over RadioGroupState. No behavior, no input, no reducer logic.

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_CONTENT, RoundedCorners};
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::theme::{ControlChromeCategory, ControlChromeState, ControlValidationState};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::radio_group::{RadioGroupState, RadioId};

// ============================================================================
// Projected State (SPEC-HAL-131 Stage 1)
// ============================================================================

/// Projected state for a single RadioButton member.
///
/// This is a pure derivation from RadioGroupState — no persistent storage.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioButtonState {
    pub checked: bool,
    pub focused: bool,
    pub active: bool,
    pub disabled: bool,
}

// ============================================================================
// RadioButton Widget (SPEC-HAL-131 Stage 1 + SPEC-HAL-208)
// ============================================================================

/// RadioButton projection widget.
///
/// Stores the member ID and optional label. All semantic state is projected
/// from RadioGroupState. This widget is a pure, stateless view — it never
/// owns checked/focused/active/disabled.
///
/// SPEC-HAL-208: Label is owned directly by this widget (INV-A1).
pub struct RadioButton {
    internal_id: WidgetInternalId,
    id: RadioId,
    /// SPEC-HAL-208 INV-A1: Owned label text. None = indicator-only.
    label: Option<String>,
    hover_t: Cell<f32>,
    hover_anim: Cell<Option<TransitionHandle>>,
    focus_t: Cell<f32>,
    focus_anim: Cell<Option<TransitionHandle>>,
}

impl RadioButton {
    /// Create a new RadioButton with the given member ID.
    pub fn new(id: RadioId) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: None,
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// SPEC-HAL-208: Create a RadioButton with an integrated label.
    pub fn with_label(id: RadioId, label: impl Into<String>) -> Self {
        Self {
            internal_id: WidgetInternalId::new(),
            id,
            label: Some(label.into()),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            focus_t: Cell::new(0.0),
            focus_anim: Cell::new(None),
        }
    }

    /// Get the RadioId of this button.
    pub fn radio_id(&self) -> RadioId {
        self.id
    }

    /// Get the integrated label text, if any.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Project state from the group.
    ///
    /// This is the sole source of semantic state for this widget.
    /// Projection rules (exact):
    /// - checked  = group.selected == Some(id)
    /// - focused  = group.focused  == Some(id)
    /// - active   = group.active   == Some(id)
    /// - disabled = group.disabled
    pub fn project(&self, group: &RadioGroupState) -> RadioButtonState {
        RadioButtonState {
            checked: group.selected == Some(self.id),
            focused: group.focused == Some(self.id),
            active: group.active == Some(self.id),
            disabled: group.disabled,
        }
    }

    /// Paint using projected state from group.
    ///
    /// This is the primary paint entry point when group state is available.
    pub fn paint_with_group(&self, cx: &mut PaintContext, rect: RectF, group: &RadioGroupState) {
        let state = self.project(group);
        self.paint_projected(cx, rect, &state);
    }

    /// Paint using pre-projected state.
    ///
    /// Internal helper — uses only the projected state, never mutates anything.
    fn paint_projected(&self, cx: &mut PaintContext, rect: RectF, state: &RadioButtonState) {
        let theme = cx.theme;
        let geom = &theme.geometry.checkbox; // Reuse checkbox geometry for radio

        // Radio circle is square-bounded, centered vertically in rect
        let circle_size = geom.size;
        let circle_y = rect.y + (rect.height - circle_size) / 2.0;
        let circle_rect = RectF::new(rect.x, circle_y, circle_size, circle_size);

        // Colors based on projected state — focus changes border color instead of adding ring
        let (bg_color, border_color) = if state.disabled {
            (theme.colors.surfaces.content, theme.colors.borders.default)
        } else if state.active || (state.focused && !state.disabled) {
            (theme.colors.surfaces.content, theme.colors.borders.focus)
        } else {
            let hover_border = theme
                .colors
                .borders
                .default
                .lerp(theme.colors.borders.focus, self.hover_t.get());
            (theme.colors.surfaces.content, hover_border)
        };

        // Circular radius = half the size
        let outer_radius = circle_size * geom.checkmark_leg_ratio;
        let border_thickness = geom.border_thickness;

        // Build decoration stack with border (focus is painted separately as
        // a hairline stroke below — no shadow ring).
        let stack = DecorationStack::background(bg_color, outer_radius).with_border(
            BorderStyle::new(border_thickness, border_color, outer_radius),
        );

        let deco_state = DecorationState {
            focused: false,
            focus_t: 0.0,
            hover_t: 0.0,
            draw_hover: false,
        };

        // Paint decorations: base_z=2 → border at z=2, background at z=3
        stack.paint(cx.scene, circle_rect, deco_state, 2);

        // SPEC-HAL-332 Phase 2: focus is a 1px borders.focus stroke around the
        // indicator circle (ControlFocusStyle::IndicatorStroke), never a glow.
        let focus_t_val = self.focus_t.get();
        if state.focused && !state.disabled {
            let effective_focus_t = if focus_t_val > 0.001 {
                focus_t_val
            } else {
                1.0
            };
            let chrome = theme.control_chrome(
                ControlChromeCategory::BinarySelector,
                if state.active {
                    ControlChromeState::Captured
                } else {
                    ControlChromeState::Focused
                },
                ControlValidationState::Neutral,
            );
            let ring_radius =
                theme.chrome_radius(ControlChromeCategory::BinarySelector, outer_radius, true);
            cx.scene.push_border_rounded_rect(
                circle_rect,
                chrome.focus_color.with_alpha(effective_focus_t),
                chrome.focus_width,
                RoundedCorners::uniform(ring_radius),
                crate::core::paint::LAYER_FOCUS,
                None,
            );
        }

        // Draw selection dot if checked (widget-specific glyph)
        if state.checked {
            let dot_color = if state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.accents.primary
            };

            let inset = geom.checkmark_inset;
            let dot_size = circle_size - inset - inset;
            let dot_rect = RectF::new(
                circle_rect.x + inset,
                circle_rect.y + inset,
                dot_size,
                dot_size,
            );
            let dot_radius = dot_size * geom.checkmark_leg_ratio;
            cx.scene.push_rounded_rect(
                dot_rect,
                dot_color,
                RoundedCorners::uniform(dot_radius),
                4,
                None,
            );
        }

        // SPEC-HAL-208 INV-C1: Paint label text after indicator
        if let Some(label_text) = &self.label {
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);

            let label_x = rect.x + circle_size + geom.label_gap;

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

            let text_color = if state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.typography.primary
            };
            cx.text_engine.draw(
                &run,
                label_x,
                label_y,
                text_color,
                LAYER_CONTENT + 2,
                cx.scene,
            );
        }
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
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Height = control_height for consistent alignment with TextField/SpinBox/etc.
        let width = constraints.max_width;
        let height = cx.theme.geometry.text_field.height;
        let height = height.clamp(constraints.min_height, constraints.max_height);
        LayoutResult::fit(Size::new(width, height))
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

        // Default paint without group state — paint as unchecked, unfocused, inactive, enabled
        let default_state = RadioButtonState {
            checked: false,
            focused: false,
            active: false,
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
        "RadioButton"
    }
}
