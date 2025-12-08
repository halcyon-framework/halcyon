// RFC-HAL-101: TextField Widget Stage-4
// Caret rendering with proper frame timing (no Instant in PaintContext)

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};
use std::cell::Cell;

/// Stage-4 TextField widget.
///
/// Displays text or placeholder with themed styling.
/// Proper hit-testing, focus/blur lifecycle, hover lifecycle.
/// Visible caret with blinking driven by frame_time_ms.
/// No selection or editing in this stage.
pub struct TextField {
    id: WidgetInternalId,
    text: String,
    placeholder: String,
    focused: bool,
    hover: bool,
    // Stage-4: Caret state using milliseconds from EngineTicker
    caret_visible: Cell<bool>,
    last_blink_ms: Cell<u64>,
    caret_pos: Cell<f32>,
}

impl TextField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: String::new(),
            placeholder: String::new(),
            focused: false,
            hover: false,
            caret_visible: Cell::new(false),
            last_blink_ms: Cell::new(0),
            caret_pos: Cell::new(0.0),
        }
    }

    /// RFC-HAL-101 Stage-4: Update caret blink state using frame time.
    /// Called from event handlers that have access to EventContext.
    fn update_caret_blink(&self, cx: &EventContext, blink_interval_ms: u64) {
        if !self.focused {
            return;
        }
        let now_ms = cx.frame_time_ms();
        let last_ms = self.last_blink_ms.get();
        if now_ms.saturating_sub(last_ms) >= blink_interval_ms {
            self.caret_visible.set(!self.caret_visible.get());
            self.last_blink_ms.set(now_ms);
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

impl Default for TextField {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TextField {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Widget for TextField {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = cx.theme.geometry.text_field;
        let height = geom.height;
        let width = constraints.max_width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let t = cx.theme;
        let geom = t.geometry.text_field;

        // 5.2 Border - draw first (behind background)
        let border_color = if self.focused {
            t.colors.border_focused
        } else {
            t.colors.border
        };
        cx.scene
            .push_rounded_rect(rect, border_color, geom.radius, 0);

        // 5.1 Background - inset by 1px for border effect
        let bg_color = t.colors.surface;
        let inset_rect = RectF::new(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.width - 2.0,
            rect.height - 2.0,
        );
        cx.scene
            .push_rounded_rect(inset_rect, bg_color, (geom.radius - 1.0).max(0.0), 1);

        // Stage-4: Correct baseline computation
        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;
        let line_height = t.typography.line_height;

        let text_x = rect.x + padding_x;
        // Baseline y = rect.y + padding_y + baseline_offset
        let baseline_y = rect.y + padding_y + baseline_offset;

        // Stage-4: Compute caret x position (at end of text, or start if empty)
        let caret_x = if !self.text.is_empty() {
            // Draw text and compute caret position at end
            let color = t.colors.text;
            let run = cx.text_engine.shape(&self.text, font_size);
            let advance = run.width;
            cx.text_engine
                .draw(&run, text_x, baseline_y, color, cx.scene);
            text_x + advance
        } else {
            // Text is empty - draw placeholder if present, but caret at start position
            if !self.placeholder.is_empty() {
                let mut color = t.colors.placeholder;
                color.a = t.typography.placeholder_opacity;
                let run = cx.text_engine.shape(&self.placeholder, font_size);
                cx.text_engine
                    .draw(&run, text_x, baseline_y, color, cx.scene);
            }
            text_x
        };
        self.caret_pos.set(caret_x);

        // Stage-4: Paint caret if focused and visible (blink state updated via event handlers)
        if self.focused && self.caret_visible.get() {
            let caret_thickness = t.typography.caret_thickness;
            // Stage-4: Caret vertical alignment - approximate ascent at 85% of line_height
            let caret_height = line_height;
            let caret_y = baseline_y - line_height * 0.85;

            cx.scene.push_rect(
                RectF::new(self.caret_pos.get(), caret_y, caret_thickness, caret_height),
                t.colors.caret,
                3, // z-index after text
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-009: Only handle in Target phase
        if phase != EventPhase::Target {
            return false;
        }

        // Stage-4: Update caret blink on any event (blink_interval from theme default 530ms)
        self.update_caret_blink(cx, 530);

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    // RFC-HAL-100: Only respond to primary button
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    tracing::info!("TextField: PointerDown → requesting focus");
                    // Request focus through proper channel
                    cx.request_focus();
                    self.focused = true;
                    true
                }
                // PointerUp, PointerMove handled by hover lifecycle
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    // RFC-HAL-038: Focus system - TextField accepts keyboard focus
    fn focusable(&self) -> bool {
        true
    }

    // RFC-HAL-038: Focus lifecycle - authoritative source for focus state
    // RFC-HAL-101 Stage-4: Caret management on focus using frame_time_ms
    fn on_focus(&mut self, cx: &mut EventContext) {
        tracing::info!("TextField: on_focus");
        self.focused = true;
        // Stage-4: Show caret and reset blink timer using frame time
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_blur");
        self.focused = false;
        // Stage-4: Hide caret on blur
        self.caret_visible.set(false);
    }

    // RFC-HAL-038 Stage-7: Hover lifecycle - authoritative source for hover state
    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_enter");
        self.hover = true;
        // Stage-4: Update caret blink on hover (for continuous updates while mouse over widget)
        self.update_caret_blink(cx, 530);
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_leave");
        self.hover = false;
    }
}
