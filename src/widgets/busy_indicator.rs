// RFC-HAL-211: BusyIndicator (Indeterminate Progress)
// Display-only observer. Renders animated indeterminate "working" state.
// RFC-HAL-208: Integrated label support — label is owned, not a child widget.
//
// INV-A1: No state authority.
// INV-A2: No async ownership.
// INV-A3: No implicit transitions.
// INV-C1: Busy is explicit (widget is always indeterminate by construction).
// INV-C2: Busy animation is purely visual (no progress, no duration, no completion).
// INV-C3: Busy does not transition to determinate.
// INV-D1: Non-interactive (no focus, no pointer, no keyboard).
// INV-D2: Geometry is self-contained.
// INV-D3: Optional label is visual only.
// INV-E1: No time authority (no clocks, no scheduling, no inferred elapsed time).
// INV-E2: Animation is frame-driven only (uses frame_time_ms from global frame loop).
// INV-F1: Application-layer feeding only.
// INV-F2: No change emission.
// INV-G1: Disabled is visual only.
// INV-H1: Deterministic rendering (same frame_time_ms → same output).
// INV-H2: Zero allocation steady state.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::RoundedCorners;
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Animation cycle duration in milliseconds.
/// INV-E1: Not a clock — just a modular constant for phase computation.
const CYCLE_MS: u64 = 1500;

// ============================================================================
// Widget (RFC-HAL-211)
// ============================================================================

/// BusyIndicator widget — indeterminate progress visualization.
///
/// Display-only. Renders a horizontal track with a sliding indicator bar
/// that cycles continuously. Animation is driven entirely by `frame_time_ms`
/// from the global frame loop (INV-E2).
///
/// This widget never accepts input, never emits events, never owns timing.
/// The indicator is always indeterminate by construction (INV-C1).
pub struct BusyIndicator {
    id: WidgetInternalId,
    /// RFC-HAL-208: Owned label text. Visual only (INV-D3).
    label: Option<String>,
    /// Visual-only disabled state (INV-G1).
    disabled: bool,
}

impl BusyIndicator {
    /// Create a new BusyIndicator.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: None,
            disabled: false,
        }
    }

    /// RFC-HAL-208: Set label (builder pattern). Visual only (INV-D3).
    pub fn with_label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Set disabled state. Visual only — affects colors, not logic (INV-G1).
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }
}

impl Default for BusyIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for BusyIndicator {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for BusyIndicator {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.busy_indicator;
        let track_height = geom.track_thickness;
        let track_width = geom.track_length;

        let mut total_width = track_width;
        let mut height = track_height;

        // Account for label height
        if self.label.is_some() {
            let font_size = cx.theme.typography.font_size;
            let metrics = cx.text_engine.font_metrics(font_size);
            let label_height = metrics.ascent + metrics.descent;
            height = height.max(label_height);
        }

        // Account for label width
        if let Some(label_text) = &self.label {
            let font_size = cx.theme.typography.font_size;
            let (text_width, _) = cx.text_engine.measure(label_text, font_size);
            total_width += geom.label_gap + text_width;
        }

        let width = total_width.min(constraints.max_width);
        let height = height.clamp(constraints.min_height, constraints.max_height);
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let theme = cx.theme;
        let geom = &theme.geometry.busy_indicator;

        let track_length = geom.track_length;
        let track_thickness = geom.track_thickness;
        let track_radius = geom.radius;

        // Track centered vertically
        let track_y = rect.y + (rect.height - track_thickness) * 0.5;
        let track_rect = RectF::new(rect.x, track_y, track_length, track_thickness);

        // Track background + border
        let track_bg = theme.colors.surfaces.content;
        let track_border = theme.colors.borders.default;

        let stack = DecorationStack::background(track_bg, track_radius).with_border(
            BorderStyle::new(geom.border_thickness, track_border, track_radius),
        );

        let deco_state = DecorationState {
            focused: false,
            focus_t: 0.0,
            hover_t: 0.0,
            draw_hover: false,
        };
        stack.paint(cx.scene, track_rect, deco_state, 2);

        // INV-E2: Animation driven by frame_time_ms from global frame loop.
        // INV-H1: Same frame_time_ms → same output (deterministic).
        // INV-C2: Purely visual — no progress, no duration, no completion.
        let indicator_width = track_length * geom.indicator_ratio;
        let travel = track_length - indicator_width;

        // Compute phase: ping-pong motion (0→1→0 cycle)
        let phase_raw = (cx.frame_time_ms() % CYCLE_MS) as f32 / CYCLE_MS as f32;
        // Ping-pong: 0→0.5 maps to 0→1, 0.5→1 maps to 1→0
        let t = if phase_raw < 0.5 {
            phase_raw * 2.0
        } else {
            (1.0 - phase_raw) * 2.0
        };

        // Ease in-out for smooth motion
        let eased = t * t * (3.0 - 2.0 * t);
        let indicator_x = rect.x + eased * travel;

        let indicator_rect = RectF::new(indicator_x, track_y, indicator_width, track_thickness);
        let indicator_color = if self.disabled {
            theme.colors.borders.default
        } else {
            theme.colors.accents.primary
        };
        // Path pipeline (radius > 0) for correct z-ordering with rounded background
        cx.scene.push_rounded_rect(
            indicator_rect,
            indicator_color,
            RoundedCorners::uniform(track_radius),
            3,
            None,
        );

        // RFC-HAL-208: Paint label text after track
        if let Some(label_text) = &self.label {
            let text_x = rect.x + track_length + geom.label_gap;
            let font_size = theme.typography.font_size;
            let run = cx.text_engine.shape(label_text, font_size);
            let metrics = cx.text_engine.font_metrics(font_size);
            let baseline_y = rect.y
                + compute_control_text_baseline_y(
                    rect.height,
                    metrics.ascent,
                    metrics.descent,
                    theme.typography.baseline_offset,
                );
            let label_y = baseline_y - metrics.ascent;
            let text_color = if self.disabled {
                theme.colors.typography.muted
            } else {
                theme.colors.typography.primary
            };
            cx.text_engine
                .draw(&run, text_x, label_y, text_color, cx.scene);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    // INV-D1: Non-interactive. No hit-testing, no focus, no input.
    fn hit_testable(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        false
    }
}
