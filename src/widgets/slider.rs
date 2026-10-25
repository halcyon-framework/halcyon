// SPEC-HAL-210: Slider Control
// SPEC-HAL-208: Integrated label support — label is owned, not a child widget.
// Scalar value emitter with continuous drag and keyboard adjustment.
// Binding choice: f32 via ChangeWriter::set_f32.

use std::cell::Cell;

use crate::core::animation::{Animation, Easing, TransitionHandle};
use crate::core::event::{
    Event, EventPhase, KeyCode, KeyboardAuthorityMode, PointerButton, PointerEventKind,
};
use crate::core::layout::{
    Constraints, ControlPartRequirement, ControlPartsRequest, ControlPartsRequirements,
    ControlSideRequirements, LayoutResult, ResolvedControlParts,
};
use crate::core::math::{Point, RectF, Size, snap_to_physical};
use crate::core::paint::{LAYER_CONTENT, RoundedCorners, TrackDisplayStyle};
use crate::core::paragraph::TextAlign;
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::theme::{ControlChromeCategory, ControlChromeState, ControlValidationState};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::form_binder::{BindingKey, ChangeWriter};
use crate::utils::id::WidgetInternalId;
use crate::widgets::text_field::TextField;

// ============================================================================
// State & Events (SPEC-HAL-210)
// ============================================================================

/// Slider state vector.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderState {
    pub value: f32,
    pub disabled: bool,
    pub focused: bool,
    pub active: bool,
}

/// Semantic events for the slider — closed set.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SliderEvent {
    /// Set value to exact position (from pointer drag or click).
    SetValue(f32),
    /// Adjust value by delta (from keyboard).
    Adjust(f32),
    FocusGain,
    FocusLoss,
}

/// Domain specification for the slider.
#[derive(Copy, Clone, Debug)]
pub struct SliderDomain {
    pub min: f32,
    pub max: f32,
    /// Optional step. When set, values snap to multiples of step relative to min.
    pub step: Option<f32>,
}

impl SliderDomain {
    /// Clamp and optionally snap a value to the domain.
    pub(crate) fn constrain(&self, value: f32) -> f32 {
        let clamped = value.clamp(self.min, self.max);
        if let Some(step) = self.step {
            if step > 0.0 {
                let steps = ((clamped - self.min) / step).round();
                (self.min + steps * step).clamp(self.min, self.max)
            } else {
                clamped
            }
        } else {
            clamped
        }
    }

    /// Default keyboard delta: step if set, otherwise 1% of range.
    pub(crate) fn small_delta(&self) -> f32 {
        self.step.unwrap_or((self.max - self.min) * 0.01)
    }

    /// Page delta: 10x small delta, clamped to range.
    pub(crate) fn large_delta(&self) -> f32 {
        (self.small_delta() * 10.0).min(self.max - self.min)
    }

    /// Normalized position [0, 1] for a given value.
    pub(crate) fn normalize(&self, value: f32) -> f32 {
        let range = self.max - self.min;
        if range <= 0.0 {
            0.0
        } else {
            ((value - self.min) / range).clamp(0.0, 1.0)
        }
    }

    /// Denormalize a [0, 1] position to a domain value.
    pub(crate) fn denormalize(&self, t: f32) -> f32 {
        self.min + t.clamp(0.0, 1.0) * (self.max - self.min)
    }
}

/// Which side the editable value field appears on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueFieldSide {
    /// Value field appears to the left of the track.
    Left,
    /// Value field appears to the right of the track.
    #[default]
    Right,
}

/// Side of a horizontal Slider's owned caption; numeric-field side is independent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderLabelSide {
    Left,
    #[default]
    Right,
}

/// Pure reducer for Slider state.
///
/// Returns `Some(new_value)` when value actually changes.
/// Returns `None` otherwise.
pub fn reduce_slider(
    state: &mut SliderState,
    event: SliderEvent,
    domain: &SliderDomain,
) -> Option<f32> {
    // SPEC-HAL-210 INV-G1: Disabled is absolute
    if state.disabled {
        return None;
    }

    match event {
        SliderEvent::SetValue(raw) => {
            let new_value = domain.constrain(raw);
            if (new_value - state.value).abs() > f32::EPSILON {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        SliderEvent::Adjust(delta) => {
            let new_value = domain.constrain(state.value + delta);
            if (new_value - state.value).abs() > f32::EPSILON {
                state.value = new_value;
                Some(new_value)
            } else {
                None
            }
        }
        SliderEvent::FocusGain => {
            state.focused = true;
            None
        }
        SliderEvent::FocusLoss => {
            state.focused = false;
            state.active = false;
            None
        }
    }
}

// ============================================================================
// Widget (SPEC-HAL-210 + SPEC-HAL-208)
// ============================================================================

/// Slider widget.
///
/// Scalar value emitter within a fixed domain. Supports continuous pointer
/// drag and keyboard adjustment. Value label is optional and owned.
///
/// SPEC-HAL-210 INV-A2: Single scalar value (f32).
/// SPEC-HAL-210 INV-F1: Emits via ChangeWriter::set_f32.
pub struct Slider {
    id: WidgetInternalId,
    state: SliderState,
    domain: SliderDomain,
    /// SPEC-HAL-210 INV-C3: Owned value label. None = no value display.
    label: Option<String>,
    label_side: SliderLabelSide,
    /// Pre-formatted value text buffer. Updated on value change to avoid per-frame allocation.
    value_text: String,
    /// Format function for value display. Default: "{value:.1}".
    value_formatter: Option<Box<dyn Fn(f32) -> String>>,
    /// Show value label.
    show_value: bool,
    /// Callback invoked on value change.
    on_value_changed: Option<Box<dyn FnMut(f32)>>,
    /// SPEC-HAL-207: Binding key + writer for change store emission.
    binding: Option<(BindingKey, ChangeWriter)>,
    /// Layout-computed bounds for hit-testing.
    layout_bounds: Cell<Size>,
    /// Cached geometry from layout for use in handle_event.
    cached_track_length: f32,
    aligned_parts: Option<ResolvedControlParts>,
    cached_thumb_diameter: f32,
    /// Layout-measured label rect relative to the track end and control center.
    cached_label_rect: Option<RectF>,
    /// Layout-reserved width for the label, value field, and their gaps.
    cached_part_width: f32,
    /// Actual rendered track width from last paint.
    cached_paint_width: Cell<f32>,
    cached_thumb_snapped: Cell<f32>,
    hover_t: Cell<f32>,
    hover_anim: Cell<Option<TransitionHandle>>,
    drag_anim: Cell<Option<TransitionHandle>>,
    thumb_render_t: Cell<f32>,
    thumb_anim: Cell<Option<TransitionHandle>>,
    display_style: TrackDisplayStyle,
    /// Embedded TextField for direct value editing (ComboBox pattern).
    value_field: TextField,
    /// Whether value field is in edit mode.
    value_editing: bool,
    /// Value when editing started (for revert on Escape).
    value_edit_start: f32,
    /// Cached value field rect (widget-local coords) from paint, for hit-testing.
    cached_value_field_rect: Cell<RectF>,
    /// Which side the value field appears on (Left or Right).
    value_field_side: ValueFieldSide,
    /// Cached widget-local x where the track starts. Set in paint, read by
    /// x_to_value/x_to_value_bar so hit-testing matches the side-aware paint.
    cached_track_offset_x: Cell<f32>,
    /// Cached from layout for enter_value_edit (EventContext has no theme).
    cached_font_size: f32,
    /// Cached from layout for enter_value_edit (EventContext has no theme).
    cached_text_field_padding_x: f32,
}

impl Slider {
    /// Create a new slider with the given domain.
    pub fn new(min: f32, max: f32) -> Self {
        let domain = SliderDomain {
            min,
            max,
            step: None,
        };
        let value = domain.constrain(min);
        Self {
            id: WidgetInternalId::new(),
            state: SliderState {
                value,
                disabled: false,
                focused: false,
                active: false,
            },
            domain,
            label: None,
            label_side: SliderLabelSide::Right,
            value_text: String::new(),
            value_formatter: None,
            show_value: false,
            on_value_changed: None,
            binding: None,
            layout_bounds: Cell::new(Size::zero()),
            cached_track_length: 0.0,
            aligned_parts: None,
            cached_thumb_diameter: 0.0,
            cached_label_rect: None,
            cached_part_width: 0.0,
            cached_paint_width: Cell::new(0.0),
            cached_thumb_snapped: Cell::new(0.0),
            hover_t: Cell::new(0.0),
            hover_anim: Cell::new(None),
            drag_anim: Cell::new(None),
            thumb_render_t: Cell::new(0.0),
            thumb_anim: Cell::new(None),
            display_style: TrackDisplayStyle::Track,
            value_field: {
                let mut tf = TextField::new().with_text_align(TextAlign::Center);
                tf.set_embedded(true);
                tf.set_input_filter(|c| c.is_ascii_digit() || c == '.' || c == '-');
                tf
            },
            value_editing: false,
            value_edit_start: 0.0,
            cached_value_field_rect: Cell::new(RectF::zero()),
            value_field_side: ValueFieldSide::Right,
            cached_track_offset_x: Cell::new(0.0),
            // INV-CONSTRUCTOR-FALLBACK: synced from theme in layout()
            cached_font_size: 13.0,
            cached_text_field_padding_x: 0.0,
        }
    }

    /// Place the editable value field on the given side of the track.
    pub fn with_value_field_side(mut self, side: ValueFieldSide) -> Self {
        self.value_field_side = side;
        self
    }

    /// Place the owned caption on a horizontal track's side. Default: Right.
    /// Left is supported by Track/Bar/Pill; a labeled Radial configuration is rejected.
    /// This does not move the numeric field or change input/value semantics.
    pub fn with_label_side(mut self, side: SliderLabelSide) -> Self {
        self.label_side = side;
        self
    }

    /// Create a slider with a step value.
    pub fn with_step(mut self, step: f32) -> Self {
        self.domain.step = Some(step);
        self.state.value = self.domain.constrain(self.state.value);
        self
    }

    /// Set the initial value.
    pub fn with_value(mut self, value: f32) -> Self {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
        self
    }

    /// SPEC-HAL-208: Set label (builder pattern).
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Enable value display.
    pub fn with_value_display(mut self) -> Self {
        self.show_value = true;
        self.update_value_text();
        self
    }

    /// Set a custom value formatter.
    pub fn with_value_formatter<F>(mut self, f: F) -> Self
    where
        F: Fn(f32) -> String + 'static,
    {
        self.value_formatter = Some(Box::new(f));
        self.update_value_text();
        self
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
    }

    /// Get current value.
    pub fn value(&self) -> f32 {
        self.state.value
    }

    /// SPEC-HAL-319: Read display style (used by tree snapshot for diff reporting).
    pub fn display_style(&self) -> TrackDisplayStyle {
        self.display_style
    }

    /// Set the value changed callback (builder pattern).
    pub fn on_value_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32) + 'static,
    {
        self.on_value_changed = Some(Box::new(callback));
        self
    }

    /// SPEC-HAL-207 INV-F1: Configure binding for change store emission.
    pub fn set_binding(&mut self, key: &str, writer: ChangeWriter) {
        let binding_key = writer.intern(key);
        self.binding = Some((binding_key, writer));
    }

    /// Get immutable reference to state.
    pub fn state(&self) -> &SliderState {
        &self.state
    }

    /// Process a semantic event through the reducer.
    fn on_semantic_event(&mut self, event: SliderEvent) -> Option<f32> {
        let result = reduce_slider(&mut self.state, event, &self.domain);

        if let Some(new_value) = result {
            // Update value text (no allocation if show_value is false)
            if self.show_value {
                self.update_value_text();
            }
            if let Some(callback) = &mut self.on_value_changed {
                callback(new_value);
            }
            // SPEC-HAL-210 INV-F1: Emit via ChangeWriter::set_f32
            if let Some((key, writer)) = &self.binding {
                writer.set_f32(*key, new_value);
            }
        }

        result
    }

    /// Update the cached value text from current state.
    fn update_value_text(&mut self) {
        if self.show_value {
            self.value_text.clear();
            if let Some(formatter) = &self.value_formatter {
                self.value_text = formatter(self.state.value);
            } else {
                use std::fmt::Write;
                let _ = write!(self.value_text, "{:.1}", self.state.value);
            }
        }
    }

    /// Convert a local X position to a domain value.
    /// Convert a local X position to a domain value using cached geometry.
    fn x_to_value(&self, local_x: f32) -> f32 {
        let track_w = self
            .aligned_parts
            .map_or(self.cached_paint_width.get(), |p| p.body.width);
        let thumb_d = if self.aligned_parts.is_some() {
            self.cached_thumb_diameter
        } else {
            self.cached_thumb_snapped.get()
        };
        let thumb_radius = thumb_d * 0.5;
        let usable = track_w - thumb_d;
        // Translate widget-local x to track-local x (track may be offset when
        // value field is on the left).
        let track_local_x = local_x
            - self
                .aligned_parts
                .map_or(self.cached_track_offset_x.get(), |p| p.body.x);
        let t = if usable > 0.0 {
            ((track_local_x - thumb_radius) / usable).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.domain.denormalize(t)
    }

    /// Set the display style (builder pattern).
    pub fn with_display_style(mut self, style: TrackDisplayStyle) -> Self {
        self.display_style = style;
        self
    }

    /// SPEC-HAL-319: Mutate display style in place (used by ConfigureWidget).
    pub fn set_display_style(&mut self, style: TrackDisplayStyle) {
        self.display_style = style;
    }

    /// SPEC-HAL-319: Mutate value in place (used by ConfigureWidget).
    pub fn set_value(&mut self, value: f32) {
        self.state.value = self.domain.constrain(value);
        self.update_value_text();
    }

    /// Convert a local X position to a domain value for bar style (no thumb offset).
    fn x_to_value_bar(&self, local_x: f32) -> f32 {
        let track_local_x = local_x
            - self
                .aligned_parts
                .map_or(self.cached_track_offset_x.get(), |p| p.body.x);
        let width = self
            .aligned_parts
            .map_or(self.cached_paint_width.get(), |p| p.body.width);
        let t = (track_local_x / width).clamp(0.0, 1.0);
        self.domain.denormalize(t)
    }

    fn value_field_rect(&self) -> RectF {
        self.aligned_parts.map_or_else(
            || self.cached_value_field_rect.get(),
            |p| p.value.unwrap_or(RectF::zero()),
        )
    }

    fn aligned_body_has_travel(&self) -> bool {
        self.aligned_parts.is_none_or(|p| {
            p.body.width
                > if self.display_style == TrackDisplayStyle::Track {
                    self.cached_thumb_diameter
                } else {
                    0.0
                }
        })
    }

    fn label_rect(&self, track_end: f32, control_height: f32) -> Option<RectF> {
        if let Some(parts) = self.aligned_parts {
            return parts.label;
        }
        let mut rect = self.cached_label_rect?;
        rect.x += track_end;
        rect.y += control_height * 0.5;
        Some(rect)
    }

    fn paint_label(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        track_x: f32,
        actual_track_w: f32,
        value_field_width: f32,
    ) {
        let theme = cx.theme;
        let geom = &theme.geometry.slider;

        // Label is always drawn after the track end.
        let mut label_x = track_x + actual_track_w;
        let mut label_w = 0.0_f32;

        // SPEC-HAL-208 INV-C2: Paint label text after track
        if let (Some(label_text), Some(label_rect)) = (
            &self.label,
            self.label_rect(track_x + actual_track_w - rect.x, rect.height),
        ) {
            label_x = rect.x + label_rect.x;
            label_w = label_rect.width;
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);
            let label_y = rect.y + label_rect.y;
            let text_color = if self.state.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.typography.primary
            };
            cx.text_engine
                .draw(&run, label_x, label_y, text_color, LAYER_CONTENT, cx.scene);
        }

        // SPEC-HAL-210 INV-C2 (revised): Value label may be editable.
        if self.show_value {
            let font_size = theme.typography.input_font_size;

            // Value field x depends on configured side.
            let value_field_x = if let Some(parts) = self.aligned_parts {
                rect.x + parts.value.unwrap().x
            } else {
                match self.value_field_side {
                    ValueFieldSide::Right => {
                        // Right of track (after the label, if any).
                        if self.label.is_some() {
                            label_x + label_w + geom.label_gap
                        } else {
                            track_x + actual_track_w + geom.label_gap
                        }
                    }
                    ValueFieldSide::Left => rect.x,
                }
            };

            let value_rect = RectF::new(value_field_x, rect.y, value_field_width, rect.height);
            // Cache rect in widget-local coords for hit-testing.
            if self.aligned_parts.is_none() {
                self.cached_value_field_rect.set(RectF::new(
                    value_field_x - rect.x,
                    0.0,
                    value_field_width,
                    rect.height,
                ));
            }

            // Sunken input background (always visible, editing or not).
            let scale = cx.scale_factor;
            let one_px = cx.one_px();
            let bx = snap_to_physical(value_rect.x, scale);
            let by = snap_to_physical(value_rect.y, scale);
            let br = snap_to_physical(value_rect.x + value_rect.width, scale);
            let bb = snap_to_physical(value_rect.y + value_rect.height, scale);
            let bw = br - bx;
            let bh = bb - by;
            let snapped = RectF::new(bx, by, bw, bh);

            let bg_color = theme.colors.surfaces.content;
            cx.scene.push_rect(snapped, bg_color, 3, cx.scene_key);

            let shadow = theme.colors.borders.shadow;
            let highlight = theme.colors.borders.highlight;
            cx.scene
                .push_rect(RectF::new(bx, by, bw, one_px), shadow, 4, None);
            cx.scene.push_rect(
                RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px),
                shadow,
                4,
                None,
            );
            cx.scene
                .push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, 4, None);
            cx.scene.push_rect(
                RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px),
                highlight,
                4,
                None,
            );

            if self.value_editing {
                self.value_field.paint(cx, value_rect, &[]);
            } else if !self.value_text.is_empty() {
                let (text_w, _) = cx.text_engine.measure(&self.value_text, font_size);
                let centered_x = value_rect.x + (value_field_width - text_w) / 2.0;
                let metrics = cx.text_engine.font_metrics(font_size);
                let baseline_y = rect.y
                    + compute_control_text_baseline_y(
                        rect.height,
                        metrics.ascent,
                        metrics.descent,
                        theme.typography.baseline_offset,
                    );
                let run = cx.text_engine.shape(&self.value_text, font_size);
                let text_color = if self.state.disabled {
                    theme.colors.typography.muted
                } else {
                    theme.colors.typography.primary
                };
                cx.text_engine.draw(
                    &run,
                    centered_x,
                    baseline_y - metrics.ascent,
                    text_color,
                    LAYER_CONTENT + 3,
                    cx.scene,
                );
            }
        }
    }

    fn focus_cue_width(cx: &PaintContext, captured: bool) -> f32 {
        let chrome = cx.theme.control_chrome(
            ControlChromeCategory::TrackRange,
            if captured {
                ControlChromeState::Captured
            } else {
                ControlChromeState::Focused
            },
            ControlValidationState::Neutral,
        );
        if captured && chrome.focus_width == cx.theme.focus_ring.focused_width {
            chrome.focus_width + cx.one_px()
        } else {
            chrome.focus_width
        }
    }

    fn track_is_active(&self, cx: &PaintContext) -> bool {
        !self.state.disabled && !self.value_editing && (self.state.active || cx.has_capture())
    }

    fn paint_focus_cue(&self, cx: &mut PaintContext, target: RectF, bounds: RectF) {
        if self.state.disabled
            || self.value_editing
            || self.track_is_active(cx)
            || !cx.has_focus_cue()
        {
            return;
        }
        let chrome = cx.theme.control_chrome(
            ControlChromeCategory::TrackRange,
            ControlChromeState::Focused,
            ControlValidationState::Neutral,
        );
        let width = chrome.focus_width;
        // Keep the Track cue separate from the thumb fill.
        let gap = if self.display_style == TrackDisplayStyle::Track {
            2.0 * cx.one_px()
        } else {
            0.0
        };
        let outset = width + gap;
        let expanded = target.expand(outset);
        let cue_rect = if expanded.left() >= bounds.left()
            && expanded.right() <= bounds.right()
            && expanded.top() >= bounds.top()
            && expanded.bottom() <= bounds.bottom()
        {
            expanded
        } else {
            let Some(clipped) = expanded.intersection(&bounds) else {
                return;
            };
            clipped
        };
        let radius = match self.display_style {
            TrackDisplayStyle::Track => target.height * 0.5,
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => 0.0,
            TrackDisplayStyle::Radial => chrome.radius,
        };
        let cue_radius = (radius + outset).min(cue_rect.width.min(cue_rect.height) * 0.5);
        cx.scene.push_border_rounded_rect(
            cue_rect,
            chrome.focus_color,
            width,
            RoundedCorners::uniform(cue_radius),
            crate::core::paint::LAYER_FOCUS + 1,
            None,
        );
    }

    fn paint_track_style(&self, cx: &mut PaintContext, rect: RectF) {
        if !self.aligned_body_has_travel() {
            let parts = self.aligned_parts.unwrap();
            self.paint_label(
                cx,
                rect,
                rect.x + parts.body.x,
                parts.body.width,
                parts.value.map_or(0.0, |v| v.width),
            );
            return;
        }
        let theme = cx.theme;
        let geom = &theme.geometry.slider;

        let _track_length = geom.track_length;
        let track_thickness = geom.track_thickness;
        let thumb_diameter = geom.thumb_diameter;

        // Track centered vertically
        let track_y = rect.y + (rect.height - track_thickness) * 0.5;

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel sunken sculpted border (input control).
        let scale = cx.scale_factor;
        let one_px = cx.one_px();

        // Reserve space for the optional label and value field so the track
        // (and its hit area) does not overlap them. Compute side-aware track_x.
        let (actual_track_w, track_x, value_field_width) = if let Some(parts) = self.aligned_parts {
            (
                parts.body.width,
                rect.x + parts.body.x,
                parts.value.map_or(0.0, |v| v.width),
            )
        } else {
            let font_size = theme.typography.font_size;
            let label_w = if let Some(label_text) = &self.label {
                cx.text_engine.measure(label_text, font_size).0
            } else {
                0.0
            };
            let value_field_width = if self.show_value {
                let padding_x = theme.geometry.text_field.padding_x;
                let max_text = self.max_value_text();
                let (max_w, _) = cx.text_engine.measure(&max_text, font_size);
                max_w + padding_x * 2.0
            } else {
                0.0
            };
            let label_extras = if self.label.is_some() {
                geom.label_gap + label_w
            } else {
                0.0
            };
            let value_extras = if self.show_value {
                geom.label_gap + value_field_width
            } else {
                0.0
            };
            let actual_track_w = (rect.width - label_extras - value_extras).max(0.0);
            let track_x = if self.show_value && self.value_field_side == ValueFieldSide::Left {
                rect.x + value_field_width + geom.label_gap
            } else {
                rect.x
            };

            (actual_track_w, track_x, value_field_width)
        };

        let slot_left = snap_to_physical(track_x, scale);
        let by = snap_to_physical(track_y, scale);
        let slot_right = snap_to_physical(track_x + actual_track_w, scale);
        let bb = snap_to_physical(track_y + track_thickness, scale);
        let thumb_y_logical = rect.y + (rect.height - thumb_diameter) * 0.5;
        let thumb_y_snapped = snap_to_physical(thumb_y_logical, scale);
        let thumb_diameter_snapped =
            snap_to_physical(rect.y + (rect.height + thumb_diameter) * 0.5, scale)
                - thumb_y_snapped;
        // Keep the cue outside the visible track, with the blue thumb touching
        // each visible endpoint. Label/value placement retains the outer slot.
        let cue_outset =
            Self::focus_cue_width(cx, false).max(Self::focus_cue_width(cx, true)) + 2.0 * one_px;
        let inset = if self.aligned_parts.is_some() {
            0.0
        } else {
            ((cue_outset / one_px).ceil() * one_px)
                .min(((slot_right - slot_left - thumb_diameter_snapped) * 0.5).max(0.0))
        };
        let bx = slot_left + inset;
        let br = slot_right - inset;
        let bw = br - bx;
        let bh = bb - by;
        let snapped_track = RectF::new(bx, by, bw, bh);

        // Cache the actual rendered track width and offset for handle_event pointer mapping.
        if self.aligned_parts.is_none() {
            self.cached_paint_width.set(bw);
            self.cached_track_offset_x.set(bx - rect.x);
            self.cached_thumb_snapped.set(thumb_diameter_snapped);
        }

        // Coordinate track emphasis with the complete control focus stroke.
        let focus_emphasis = if !self.value_editing && cx.has_focus_cue() {
            1.0
        } else {
            0.0
        };

        // Background fill
        let track_bg = theme.colors.surfaces.content;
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

        // Thumb (raised — circular, snapped position)
        let t = self.thumb_render_t.get();
        let thumb_travel = (bw - thumb_diameter_snapped).max(0.0);
        let thumb_x = bx + thumb_travel * t;
        let thumb_x_snapped = snap_to_physical(thumb_x, scale);

        // Filled portion of track (from track start to thumb center)
        let thumb_center_x = thumb_x_snapped + thumb_diameter_snapped * 0.5;
        let fill_width = thumb_center_x - bx;
        if fill_width > 0.0 {
            let fill_rect = RectF::new(bx, by, fill_width, bh);
            let fill_color = if self.state.disabled {
                theme.colors.borders.default
            } else {
                let blend = self.hover_t.get().max(focus_emphasis);
                theme
                    .colors
                    .accents
                    .primary
                    .lerp(theme.colors.accents.hover, blend)
            };
            cx.scene.push_rect(fill_rect, fill_color, 4, None);
        }
        let thumb_rect = RectF::new(
            thumb_x_snapped,
            thumb_y_snapped,
            thumb_diameter_snapped,
            thumb_diameter_snapped,
        );
        // Decoration grows about the value center; cached mapping keeps the resting diameter.
        let painted_thumb = if self.track_is_active(cx) {
            thumb_rect.expand(thumb_diameter_snapped * 0.125)
        } else {
            thumb_rect
        };
        let thumb_radius = painted_thumb.height * 0.5;

        let thumb_color = if self.state.disabled {
            theme.colors.typography.muted
        } else if self.track_is_active(cx) {
            theme
                .colors
                .accents
                .primary
                .lerp(theme.colors.accents.hover, self.hover_t.get())
        } else {
            theme
                .colors
                .borders
                .focus
                .lerp(theme.colors.accents.hover, self.hover_t.get())
        };

        cx.scene.push_rounded_rect(
            painted_thumb,
            thumb_color,
            RoundedCorners::uniform(thumb_radius),
            5,
            None,
        );

        self.paint_focus_cue(cx, thumb_rect, rect);
        self.paint_label(cx, rect, track_x, actual_track_w, value_field_width);
    }

    fn paint_bar_style(&self, cx: &mut PaintContext, rect: RectF) {
        if !self.aligned_body_has_travel() {
            let parts = self.aligned_parts.unwrap();
            self.paint_label(
                cx,
                rect,
                rect.x + parts.body.x,
                parts.body.width,
                parts.value.map_or(0.0, |v| v.width),
            );
            return;
        }
        let theme = cx.theme;
        let geom = &theme.geometry.track_bar;
        let slider_geom = &theme.geometry.slider;
        let _track_length = slider_geom.track_length;
        let bar_height = geom.bar_height;

        let bar_y = rect.y + (rect.height - bar_height) * 0.5;

        // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
        // 1-physical-pixel sunken sculpted border (input control).
        let scale = cx.scale_factor;
        let one_px = cx.one_px();

        // Reserve space for the optional label and value field so the bar
        // (and its hit area) does not overlap them. Compute side-aware track_x.
        let (actual_track_w, track_x, value_field_width) = if let Some(parts) = self.aligned_parts {
            (
                parts.body.width,
                rect.x + parts.body.x,
                parts.value.map_or(0.0, |v| v.width),
            )
        } else {
            let font_size = theme.typography.font_size;
            let label_w = if let Some(label_text) = &self.label {
                cx.text_engine.measure(label_text, font_size).0
            } else {
                0.0
            };
            let value_field_width = if self.show_value {
                let padding_x = theme.geometry.text_field.padding_x;
                let max_text = self.max_value_text();
                let (max_w, _) = cx.text_engine.measure(&max_text, font_size);
                max_w + padding_x * 2.0
            } else {
                0.0
            };
            let label_extras = if self.label.is_some() {
                slider_geom.label_gap + label_w
            } else {
                0.0
            };
            let value_extras = if self.show_value {
                slider_geom.label_gap + value_field_width
            } else {
                0.0
            };
            let actual_track_w = (rect.width - label_extras - value_extras).max(0.0);
            let track_x = if self.show_value && self.value_field_side == ValueFieldSide::Left {
                rect.x + value_field_width + slider_geom.label_gap
            } else {
                rect.x
            };

            (actual_track_w, track_x, value_field_width)
        };

        let bx = snap_to_physical(track_x, scale);
        let by = snap_to_physical(bar_y, scale);
        let br = snap_to_physical(track_x + actual_track_w, scale);
        let bb = snap_to_physical(bar_y + bar_height, scale);
        let bw = br - bx;
        let bh = bb - by;
        if self.aligned_parts.is_none() {
            self.cached_paint_width.set(bw);
            self.cached_track_offset_x.set(track_x - rect.x);
        }
        let snapped_bar = RectF::new(bx, by, bw, bh);

        // Background fill
        cx.scene
            .push_rect(snapped_bar, theme.colors.surfaces.content, 1, None);

        // Sunken border: shadow top-left, highlight bottom-right
        let shadow = theme.colors.borders.shadow;
        let highlight = theme.colors.borders.highlight;
        cx.scene
            .push_rect(RectF::new(bx, by, bw, one_px), shadow, 2, None);
        cx.scene.push_rect(
            RectF::new(bx, by + one_px, one_px, bh - 2.0 * one_px),
            shadow,
            2,
            None,
        );
        cx.scene
            .push_rect(RectF::new(bx, bb - one_px, bw, one_px), highlight, 2, None);
        cx.scene.push_rect(
            RectF::new(br - one_px, by + one_px, one_px, bh - 2.0 * one_px),
            highlight,
            2,
            None,
        );

        // Fill from left to value position
        let t = self.thumb_render_t.get();
        let fill_x = t * bw;
        if fill_x > 0.0 {
            let fill_rect = RectF::new(bx, bar_y, fill_x, bar_height);
            // SPEC-HAL-328 §12.4: accent fill saturates with focus / capture
            // emphasis combined into the existing hover_t-driven blend.
            let focus_emphasis = if self.track_is_active(cx) {
                1.0
            } else if !self.value_editing && cx.has_focus_cue() {
                0.5
            } else {
                0.0
            };
            let fill_color = if self.state.disabled {
                theme.colors.borders.default
            } else {
                let blend = self.hover_t.get().max(focus_emphasis);
                theme
                    .colors
                    .accents
                    .primary
                    .lerp(theme.colors.accents.hover, blend)
            };
            cx.scene.push_rect(fill_rect, fill_color, 3, None);
        }

        // Handle: vertical edge tab at value position
        let handle_w = 4.0;
        let handle_overhang = 3.0;
        let handle_x = bx + fill_x;
        let handle_color = if self.state.disabled {
            theme.colors.typography.muted
        } else if self.track_is_active(cx) {
            theme.colors.accents.primary
        } else {
            theme.colors.borders.strong
        };
        let handle_rect = RectF::new(
            handle_x - handle_w * 0.5,
            bar_y - handle_overhang,
            handle_w,
            bar_height + handle_overhang * 2.0,
        );
        let painted_handle = if self.track_is_active(cx) {
            handle_rect.expand(handle_w * 0.25)
        } else {
            handle_rect
        };
        cx.scene.push_rect(painted_handle, handle_color, 4, None);

        self.paint_focus_cue(cx, handle_rect, rect);
        self.paint_label(cx, rect, track_x, actual_track_w, value_field_width);
    }

    fn paint_radial_style(&self, cx: &mut PaintContext, rect: RectF) {
        let theme = cx.theme;
        let size = theme.geometry.track_bar.bar_height * 2.0;
        let value_field_width = if self.show_value {
            let max_text = self.max_value_text();
            cx.text_engine
                .measure(&max_text, theme.typography.font_size)
                .0
                + theme.geometry.text_field.padding_x * 2.0
        } else {
            0.0
        };
        let track_offset_x = if self.show_value && self.value_field_side == ValueFieldSide::Left {
            value_field_width + theme.geometry.slider.label_gap
        } else {
            0.0
        };
        let track_x = rect.x + track_offset_x;

        let track_color = theme.colors.surfaces.content;
        // SPEC-HAL-328 §12.4: the accent fill saturates from `accents.primary`
        // toward `accents.hover` by an emphasis factor that combines the
        // hover_t already driving the lerp with focus / capture state.
        // INV-FC-NO-NEW-GEOMETRY: same `fill_color` value used by the same
        // `push_radial_gauge` call — no new primitive.
        let focus_emphasis = if self.track_is_active(cx) {
            1.0
        } else if !self.value_editing && cx.has_focus_cue() {
            0.5
        } else {
            0.0
        };
        let fill_color = if self.state.disabled {
            theme.colors.borders.default
        } else {
            let blend = self.hover_t.get().max(focus_emphasis);
            theme
                .colors
                .accents
                .primary
                .lerp(theme.colors.accents.hover, blend)
        };

        let fill = self.thumb_render_t.get();
        let gauge_rect = RectF::new(track_x, rect.y, size, size);
        let empty_zones = [(0.0, 0.0, [0.0; 4]); 4];
        cx.scene.push_radial_gauge(
            gauge_rect,
            fill,
            if self.track_is_active(cx) { 0.20 } else { 0.15 },
            track_color,
            fill_color,
            fill_color,
            0.0,
            1.0,
            0.0,
            0,
            0,
            0,
            empty_zones,
            0,
            0,
            0.0,
            0.0,
            [0.0; 4],
            2,
            None,
        );

        self.paint_focus_cue(cx, gauge_rect, rect);
        self.cached_track_offset_x.set(track_offset_x);
        self.paint_label(cx, rect, track_x, size, value_field_width);
    }

    /// Compute the widest formatted value text in the domain range.
    /// Used to size the value field so it doesn't resize as the value changes.
    fn max_value_text(&self) -> String {
        if let Some(fmt) = &self.value_formatter {
            let a = fmt(self.domain.min);
            let b = fmt(self.domain.max);
            if a.len() >= b.len() { a } else { b }
        } else {
            let a = format!("{:.1}", self.domain.min);
            let b = format!("{:.1}", self.domain.max);
            if a.len() >= b.len() { a } else { b }
        }
    }

    /// Enter direct-edit mode for the value field.
    fn enter_value_edit(&mut self, cx: &mut EventContext) {
        self.value_editing = true;
        self.value_edit_start = self.state.value;
        self.value_field.set_text(&self.value_text);
        self.value_field.select_all();
        self.value_field.on_capture_enter(cx);
        // Explicit cache rebuild so paint sees fresh data + correct
        // ascent/descent even before the framework re-layouts.
        // Same pattern as SpinBox enter_edit_mode.
        let text_width =
            (self.value_field_rect().width - 2.0 * self.cached_text_field_padding_x).max(0.0);
        self.value_field
            .rebuild_layout_cache(text_width, self.cached_font_size, cx.text_engine());
        // The existing Slider owner requests Capture for the editor's caret and keys.
        cx.request_keyboard_capture();
        // The embedded TextField is owned (not in the tree), so set_text() marked
        // its layout cache stale but the framework's traversal won't reach it.
        // Invalidate so Slider::layout() runs before paint and rebuilds the cache
        // via the existing `if self.value_editing { self.value_field.layout(...) }`
        // branch.
        cx.invalidate_layout();
    }

    fn forward_value_event(
        &mut self,
        cx: &mut EventContext,
        event: &Event,
        phase: EventPhase,
    ) -> bool {
        if let Event::Pointer(pointer) = event {
            let field = self.value_field_rect();
            let mut local = pointer.clone();
            local.local_pos = (pointer.local_pos.0 - field.x, pointer.local_pos.1 - field.y);
            self.value_field
                .handle_event(cx, &Event::Pointer(local), phase)
        } else {
            self.value_field.handle_event(cx, event, phase)
        }
    }

    /// Commit value edit: parse, clamp, update value.
    fn commit_value_edit(&mut self) {
        let text = self.value_field.text().to_string();
        self.value_editing = false;
        if let Ok(parsed) = text.trim().parse::<f32>() {
            let clamped = self.domain.constrain(parsed);
            if (clamped - self.state.value).abs() > f32::EPSILON {
                self.state.value = clamped;
                self.update_value_text();
                if let Some(cb) = &mut self.on_value_changed {
                    cb(self.state.value);
                }
                if let Some((key, writer)) = &self.binding {
                    writer.set_f32(*key, self.state.value);
                }
            }
        }
    }

    /// Cancel value edit: revert to value at edit start.
    fn cancel_value_edit(&mut self) {
        self.value_editing = false;
        self.state.value = self.value_edit_start;
        self.update_value_text();
    }

    /// Convert pointer position to domain value for radial style (angular mapping).
    fn angle_to_value(&self, local_x: f32, local_y: f32, size: f32) -> f32 {
        let center_x = self.cached_track_offset_x.get() + size * 0.5;
        let center_y = size * 0.5;
        let dx = local_x - center_x;
        let dy = local_y - center_y;
        let angle = f32::atan2(-dx, dy); // top-center = 0, clockwise
        let norm = (angle + std::f32::consts::PI) / (2.0 * std::f32::consts::PI);
        self.domain.denormalize(norm.clamp(0.0, 1.0))
    }
}

impl Default for Slider {
    fn default() -> Self {
        Self::new(0.0, 100.0)
    }
}

impl WidgetDowncast for Slider {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Slider {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.slider;
        self.aligned_parts = None;
        self.cached_label_rect = self.label.as_ref().map(|label_text| {
            let font_size = cx.theme.typography.font_size;
            let (width, _) = cx.text_engine.measure(label_text, font_size);
            let metrics = cx.text_engine.font_metrics(font_size);
            RectF::new(
                geom.label_gap,
                compute_control_text_baseline_y(
                    0.0,
                    metrics.ascent,
                    metrics.descent,
                    cx.theme.typography.baseline_offset,
                ) - metrics.ascent,
                width,
                metrics.ascent + metrics.descent,
            )
        });
        self.cached_part_width = self
            .cached_label_rect
            .map_or(0.0, |rect| rect.x + rect.width);
        if self.display_style == TrackDisplayStyle::Radial {
            assert!(
                self.label_side == SliderLabelSide::Right || self.label.is_none(),
                "Slider left captions require a horizontal display style"
            );
            let size = cx.theme.geometry.track_bar.bar_height * 2.0;
            self.cached_track_length = size;
            self.cached_thumb_diameter = geom.thumb_diameter;
            let mut total_width = size;
            let mut height = size;
            if self.label.is_some() || self.show_value {
                let font_size = if self.show_value {
                    cx.theme
                        .typography
                        .input_font_size
                        .max(cx.theme.typography.font_size)
                } else {
                    cx.theme.typography.font_size
                };
                let metrics = cx.text_engine.font_metrics(font_size);
                let label_height = metrics.ascent + metrics.descent;
                height = height.max(label_height);
            }
            if let Some(label_rect) = self.cached_label_rect {
                total_width += label_rect.x + label_rect.width;
            }
            if self.show_value {
                let max_text = self.max_value_text();
                let font_size = cx.theme.typography.input_font_size;
                let padding_x = cx.theme.geometry.text_field.padding_x;
                self.cached_font_size = font_size;
                self.cached_text_field_padding_x = padding_x;
                let (text_w, _) = cx.text_engine.measure(&max_text, font_size);
                let value_field_width = text_w + padding_x * 2.0;
                self.cached_part_width += geom.label_gap + value_field_width;
                total_width += geom.label_gap + value_field_width;
                let tf_constraints = Constraints::tight(Size::new(value_field_width, height));
                self.value_field.layout(cx, tf_constraints, &[]);
            }
            let width = total_width.min(constraints.max_width);
            let height = height.clamp(constraints.min_height, constraints.max_height);
            self.layout_bounds.set(Size::new(width, height));
            return LayoutResult::fit(self.layout_bounds.get());
        }

        let track_height = match self.display_style {
            TrackDisplayStyle::Track => geom.thumb_diameter, // Height accommodates thumb
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                cx.theme.geometry.track_bar.bar_height
            }
            TrackDisplayStyle::Radial => unreachable!(),
        };
        let track_width = geom.track_length;

        // Cache geometry for handle_event (no theme access in EventContext).
        // This is the minimum width; paint reads rect.width and may render wider.
        self.cached_track_length = track_width;
        self.cached_thumb_diameter = geom.thumb_diameter;

        // SPEC-HAL-210 INV-D1: Layout accounts for track + label + value label
        let mut total_width = track_width;
        let mut height = track_height.max(cx.theme.geometry.text_field.height);

        if self.label.is_some() || self.show_value {
            let font_size = if self.show_value {
                cx.theme
                    .typography
                    .input_font_size
                    .max(cx.theme.typography.font_size)
            } else {
                cx.theme.typography.font_size
            };
            let metrics = cx.text_engine.font_metrics(font_size);
            let label_height = metrics.ascent + metrics.descent;
            height = height.max(label_height);
        }

        if let Some(label_rect) = self.cached_label_rect {
            total_width += label_rect.x + label_rect.width;
        }

        if self.show_value {
            let max_text = self.max_value_text();
            let font_size = cx.theme.typography.input_font_size;
            let padding_x = cx.theme.geometry.text_field.padding_x;
            self.cached_font_size = font_size;
            self.cached_text_field_padding_x = padding_x;
            let (text_w, _) = cx.text_engine.measure(&max_text, font_size);
            let value_field_width = text_w + padding_x * 2.0;
            self.cached_part_width += geom.label_gap + value_field_width;
            total_width += geom.label_gap + value_field_width;
            let tf_constraints = Constraints::tight(Size::new(value_field_width, height));
            self.value_field.layout(cx, tf_constraints, &[]);
        }

        let requirements = ControlPartsRequirements {
            leading: ControlSideRequirements {
                label: self
                    .cached_label_rect
                    .filter(|_| self.label_side == SliderLabelSide::Left)
                    .map(|r| ControlPartRequirement {
                        width: r.width,
                        gap: geom.label_gap,
                    }),
                value: (self.show_value && self.value_field_side == ValueFieldSide::Left)
                    .then_some(ControlPartRequirement {
                        width: self.cached_part_width
                            - self.cached_label_rect.map_or(0.0, |r| r.x + r.width)
                            - geom.label_gap,
                        gap: geom.label_gap,
                    }),
            },
            trailing: ControlSideRequirements {
                label: self
                    .cached_label_rect
                    .filter(|_| self.label_side == SliderLabelSide::Right)
                    .map(|r| ControlPartRequirement {
                        width: r.width,
                        gap: geom.label_gap,
                    }),
                value: (self.show_value && self.value_field_side == ValueFieldSide::Right)
                    .then_some(ControlPartRequirement {
                        width: self.cached_part_width
                            - self.cached_label_rect.map_or(0.0, |r| r.x + r.width)
                            - geom.label_gap,
                        gap: geom.label_gap,
                    }),
            },
            body_width: track_width,
            height,
        };
        let size = constraints.constrain(Size::new(total_width, height));
        let columns = match cx.control_parts_request() {
            Some(ControlPartsRequest::Measure) => {
                cx.report_control_parts(requirements);
                None
            }
            Some(ControlPartsRequest::Arrange(columns)) => Some(columns),
            None if self.label_side == SliderLabelSide::Left && self.label.is_some() => {
                Some(crate::core::layout::ControlPartColumns::new(
                    size.width,
                    requirements.leading,
                    requirements.trailing,
                ))
            }
            None => None,
        };
        if let Some(columns) = columns {
            let mut parts = columns.resolve(requirements, size.height);
            if let (Some(label), Some(measured)) = (parts.label.as_mut(), self.cached_label_rect) {
                label.y = measured.y + size.height * 0.5;
                label.height = measured.height;
            }
            self.cached_track_length = parts.body.width;
            if let Some(value) = parts.value {
                self.value_field.layout(
                    cx,
                    Constraints::tight(Size::new(value.width, value.height)),
                    &[],
                );
            }
            self.aligned_parts = Some(parts);
            self.layout_bounds.set(size);
            return LayoutResult::new(
                size,
                Size::new(
                    columns.content_width().max(size.width),
                    height.max(size.height),
                ),
            );
        }

        let width = total_width.clamp(constraints.min_width, constraints.max_width);
        let height = height.clamp(constraints.min_height, constraints.max_height);
        self.layout_bounds.set(Size::new(width, height));
        LayoutResult::fit(self.layout_bounds.get())
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.aligned_parts.is_none() {
            self.layout_bounds.set(Size::new(rect.width, rect.height));
        }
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
            if let Some(handle) = self.thumb_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.thumb_render_t.set(value);
                } else {
                    self.thumb_anim.set(None);
                    self.thumb_render_t
                        .set(self.domain.normalize(self.state.value));
                }
            } else {
                self.thumb_render_t
                    .set(self.domain.normalize(self.state.value));
            }
        }

        match self.display_style {
            TrackDisplayStyle::Track => self.paint_track_style(cx, rect),
            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => self.paint_bar_style(cx, rect),
            TrackDisplayStyle::Radial => self.paint_radial_style(cx, rect),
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

        if let Event::Pointer(pe) = event {
            if self.show_value
                && !self.state.active
                && RectF::new(
                    0.0,
                    0.0,
                    self.layout_bounds.get().width,
                    self.layout_bounds.get().height,
                )
                .contains(Point::new(pe.local_pos.0, pe.local_pos.1))
                && self
                    .value_field_rect()
                    .contains(Point::new(pe.local_pos.0, pe.local_pos.1))
            {
                cx.request_cursor(crate::core::event::CursorIcon::Text);
            }
        }

        // If editing the value field, intercept Enter/Escape and forward all other
        // events to the TextField. If TextField handles, return; otherwise fall
        // through to normal slider handling (e.g. click on track cancels edit).
        if self.value_editing {
            if let Event::Key(ke) = event {
                if ke.is_down {
                    match ke.key_code {
                        KeyCode::Enter => {
                            self.commit_value_edit();
                            return true;
                        }
                        KeyCode::Escape => {
                            self.cancel_value_edit();
                            return true;
                        }
                        _ => {}
                    }
                }
            }

            // Gate pointer events: only forward to value_field if the
            // pointer is inside the value field rect. Clicks outside
            // cancel edit and fall through to normal slider handling.
            if let Event::Pointer(pe) = event {
                let (local_x, local_y) = pe.local_pos;
                let vr = self.value_field_rect();
                if (vr.width > 0.0 && vr.contains(Point::new(local_x, local_y)))
                    || (cx.has_pointer_capture()
                        && matches!(pe.kind, PointerEventKind::Move | PointerEventKind::Up))
                {
                    // Click inside value field → forward to TextField
                    if self.forward_value_event(cx, event, phase) {
                        return true;
                    }
                } else if pe.kind == PointerEventKind::Down
                    || pe.kind == PointerEventKind::DoubleClick
                {
                    // Click outside value field → cancel edit, fall through
                    // to normal slider handling (track click, drag, etc.)
                    self.cancel_value_edit();
                    // DON'T return — fall through to the match event below
                }
                // Move/Up outside value field during editing: ignore
                // (fall through to normal handler)
            } else {
                // Non-pointer events (Key not handled above, Text, etc.)
                // → forward to value_field
                if self.forward_value_event(cx, event, phase) {
                    return true;
                }
            }
        }

        match event {
            Event::Pointer(pe) => {
                // SPEC-HAL-210 INV-D3: Full-area hit testing
                let (local_x, local_y) = pe.local_pos;
                let bounds = self.layout_bounds.get();
                let inside = local_x >= 0.0
                    && local_x <= bounds.width
                    && local_y >= 0.0
                    && local_y <= bounds.height;

                match pe.kind {
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if inside {
                            if self.show_value {
                                let vr = self.value_field_rect();
                                if vr.width > 0.0 && vr.contains(Point::new(local_x, local_y)) {
                                    self.on_semantic_event(SliderEvent::FocusGain);
                                    self.enter_value_edit(cx);
                                    // Entry keeps select-all; later presses place the caret.
                                    return true;
                                }
                            }

                            let track_width = match self.display_style {
                                TrackDisplayStyle::Radial => self.cached_track_length,
                                _ => (bounds.width - self.cached_part_width).max(0.0),
                            };
                            let logical_track_offset = if self.show_value
                                && self.value_field_side == ValueFieldSide::Left
                            {
                                self.cached_part_width
                                    - self
                                        .cached_label_rect
                                        .map_or(0.0, |label| label.x + label.width)
                            } else {
                                0.0
                            };
                            if self
                                .label_rect(logical_track_offset + track_width, bounds.height)
                                .is_some_and(|rect| rect.contains(Point::new(local_x, local_y)))
                            {
                                self.on_semantic_event(SliderEvent::FocusGain);
                                return true;
                            }

                            if let Some(parts) = self.aligned_parts {
                                if !self.aligned_body_has_travel()
                                    || !parts.body.contains(Point::new(local_x, local_y))
                                {
                                    return false;
                                }
                            }

                            // Pointer down on slider proper exits any in-progress edit (revert).
                            if self.value_editing {
                                self.cancel_value_edit();
                            }
                            self.on_semantic_event(SliderEvent::FocusGain);
                            self.state.active = true;
                            // SPEC-HAL-210 INV-B1: Set value on click position
                            let raw = match self.display_style {
                                TrackDisplayStyle::Track => self.x_to_value(local_x),
                                TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                                    self.x_to_value_bar(local_x)
                                }
                                TrackDisplayStyle::Radial => {
                                    self.angle_to_value(local_x, local_y, self.cached_track_length)
                                }
                            };
                            self.on_semantic_event(SliderEvent::SetValue(raw));
                            cx.capture_pointer(PointerButton::Primary);
                            // Keep frame loop alive during drag for smooth thumb movement
                            let keep_alive = Animation {
                                from: 0.0,
                                to: 1.0,
                                duration: 3600.0,
                                easing: Easing::Linear,
                            };
                            if let Some(handle) = cx.start_animation(keep_alive) {
                                self.drag_anim.set(Some(handle));
                            }
                            true
                        } else {
                            false
                        }
                    }
                    // SPEC-HAL-210 INV-B2: Drag is continuous intent
                    PointerEventKind::Move => {
                        if self.state.active {
                            if !self.aligned_body_has_travel() {
                                return false;
                            }
                            self.thumb_anim.set(None);
                            let raw = match self.display_style {
                                TrackDisplayStyle::Track => self.x_to_value(local_x),
                                TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                                    self.x_to_value_bar(local_x)
                                }
                                TrackDisplayStyle::Radial => {
                                    self.angle_to_value(local_x, local_y, self.cached_track_length)
                                }
                            };
                            self.on_semantic_event(SliderEvent::SetValue(raw));
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if self.state.active {
                            self.state.active = false;
                            self.drag_anim.set(None);
                            self.thumb_anim.set(None);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            // SPEC-HAL-210 INV-B3: Keyboard parity
            Event::Key(ke) if ke.is_down => {
                if !self.value_editing {
                    match ke.key_code {
                        KeyCode::Right => {
                            if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                                return false;
                            }
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(
                                    self.domain.small_delta(),
                                ));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from: old_t,
                                        to: new_t,
                                        duration: 0.08,
                                        easing: Easing::EaseOut,
                                    };
                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }
                                return true;
                            }
                            return false;
                        }
                        KeyCode::Left => {
                            if cx.keyboard_mode != KeyboardAuthorityMode::Capture {
                                return false;
                            }
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(
                                    -self.domain.small_delta(),
                                ));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from: old_t,
                                        to: new_t,
                                        duration: 0.08,
                                        easing: Easing::EaseOut,
                                    };
                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }
                                return true;
                            }
                            return false;
                        }
                        KeyCode::PageUp => {
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(
                                    self.domain.large_delta(),
                                ));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from: old_t,
                                        to: new_t,
                                        duration: 0.08,
                                        easing: Easing::EaseOut,
                                    };
                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }
                                return true;
                            }
                            return false;
                        }
                        KeyCode::PageDown => {
                            if self.state.focused {
                                let old_t = self.thumb_render_t.get();
                                self.on_semantic_event(SliderEvent::Adjust(
                                    -self.domain.large_delta(),
                                ));
                                let new_t = self.domain.normalize(self.state.value);
                                if (new_t - old_t).abs() > 0.001 {
                                    let anim = Animation {
                                        from: old_t,
                                        to: new_t,
                                        duration: 0.08,
                                        easing: Easing::EaseOut,
                                    };
                                    if let Some(handle) = cx.start_animation(anim) {
                                        self.thumb_anim.set(Some(handle));
                                    }
                                }
                                return true;
                            }
                            return false;
                        }
                        KeyCode::Home => {
                            if self.state.focused {
                                self.on_semantic_event(SliderEvent::SetValue(self.domain.min));
                                return true;
                            }
                            return false;
                        }
                        KeyCode::End => {
                            if self.state.focused {
                                self.on_semantic_event(SliderEvent::SetValue(self.domain.max));
                                return true;
                            }
                            return false;
                        }
                        _ => {}
                    }
                }
                if self.value_editing {
                    self.value_field.handle_event(cx, event, phase)
                } else {
                    false
                }
            }
            // SPEC-HAL-210 INV-B3 + SPEC-HAL-176: Plain unmodified h/l in
            // Capture mode act as small-delta decrement/increment, mirroring
            // the KeyCode::Left/Right Capture-mode behavior. h/l arrive as
            // Event::Text (not KeyDown) for unmodified letter keys per the
            // platform layer. Widget-owned interpretation in Capture mode.
            Event::Text(te) => {
                if !self.value_editing
                    && self.state.focused
                    && cx.keyboard_mode == KeyboardAuthorityMode::Capture
                    && (te.text == "h" || te.text == "l")
                {
                    let delta = if te.text == "l" {
                        self.domain.small_delta()
                    } else {
                        -self.domain.small_delta()
                    };
                    let old_t = self.thumb_render_t.get();
                    self.on_semantic_event(SliderEvent::Adjust(delta));
                    let new_t = self.domain.normalize(self.state.value);
                    if (new_t - old_t).abs() > 0.001 {
                        let anim = Animation {
                            from: old_t,
                            to: new_t,
                            duration: 0.08,
                            easing: Easing::EaseOut,
                        };
                        if let Some(handle) = cx.start_animation(anim) {
                            self.thumb_anim.set(Some(handle));
                        }
                    }
                    return true;
                }
                if self.value_editing {
                    return self.value_field.handle_event(cx, event, phase);
                }
                false
            }
            _ => {
                if self.value_editing {
                    self.value_field.handle_event(cx, event, phase)
                } else {
                    false
                }
            }
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.on_semantic_event(SliderEvent::FocusGain);
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        // Focus loss reverts in-progress edit (no implicit commit).
        if self.value_editing {
            self.cancel_value_edit();
        }
        self.on_semantic_event(SliderEvent::FocusLoss);
    }

    fn accepts_keyboard_activation(&self) -> bool {
        false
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
    }

    fn capture_eligible(&self) -> bool {
        !self.state.disabled
    }

    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        // Capture state observed via PaintContext::has_capture(); no local mirror.
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        // Capture state observed via PaintContext::has_capture(); no local mirror.
    }

    fn debug_type_name(&self) -> &'static str {
        "Slider"
    }
}
