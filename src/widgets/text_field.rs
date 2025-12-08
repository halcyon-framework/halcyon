// RFC-HAL-101: TextField Widget Stage-5
// Real text editing with logical caret index

use crate::core::event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};
use std::cell::Cell;

/// Stage-5 TextField widget.
///
/// Displays text or placeholder with themed styling.
/// Proper hit-testing, focus/blur lifecycle, hover lifecycle.
/// Visible caret with blinking driven by frame_time_ms.
/// Real text editing with logical caret index.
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
    // Stage-4C: Font metrics computed once in layout(), used in paint()
    ascent: f32,
    descent: f32,
    // Stage-5: Logical caret index (byte offset into text)
    caret_index: usize,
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
            // Stage-4C: Will be set by layout()
            ascent: 0.0,
            descent: 0.0,
            // Stage-5: Caret starts at beginning
            caret_index: 0,
        }
    }

    /// RFC-HAL-101 Stage-4: Update caret blink state using frame time.
    /// Called from event handlers that have access to EventContext.
    fn update_caret_blink(&self, cx: &EventContext, blink_interval_ms: u64) {
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), blink_interval_ms);
    }

    /// RFC-HAL-101 Stage-4C: Update caret blink from raw frame time.
    /// Can be called from paint() using PaintContext::frame_time_ms().
    fn update_caret_blink_from_frame_time(&self, now_ms: u64, blink_interval_ms: u64) {
        if !self.focused {
            return;
        }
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
        self.caret_index = self.caret_index.min(self.text.len());
    }

    // =========================================================================
    // Stage-5: Text editing helpers
    // =========================================================================

    /// Reset caret blink to visible (call after any caret movement or text edit)
    fn reset_caret_blink(&self, cx: &EventContext) {
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    /// Insert text at caret position
    fn insert_text_at_caret(&mut self, s: &str) {
        let mut buf = String::new();
        buf.push_str(&self.text[..self.caret_index]);
        buf.push_str(s);
        buf.push_str(&self.text[self.caret_index..]);
        self.text = buf;
        self.caret_index += s.len();
    }

    /// Delete character before caret (Backspace)
    fn delete_backspace(&mut self) {
        if self.caret_index == 0 {
            return;
        }
        // Find previous char boundary
        let mut prev = 0;
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx >= self.caret_index {
                break;
            }
            prev = byte_idx;
        }
        self.text.drain(prev..self.caret_index);
        self.caret_index = prev;
    }

    /// Delete character at caret (Delete key)
    fn delete_forward(&mut self) {
        if self.caret_index >= self.text.len() {
            return;
        }
        // Find next char boundary
        let mut next = self.text.len();
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx > self.caret_index {
                next = byte_idx;
                break;
            }
        }
        self.text.drain(self.caret_index..next);
    }

    /// Move caret left by one character
    fn move_caret_left(&mut self) {
        if self.caret_index == 0 {
            return;
        }
        let mut prev = 0;
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx >= self.caret_index {
                break;
            }
            prev = byte_idx;
        }
        self.caret_index = prev;
    }

    /// Move caret right by one character
    fn move_caret_right(&mut self) {
        if self.caret_index >= self.text.len() {
            return;
        }
        let mut found = self.text.len();
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx > self.caret_index {
                found = byte_idx;
                break;
            }
        }
        self.caret_index = found;
    }

    /// Move caret to beginning of text
    fn move_caret_home(&mut self) {
        self.caret_index = 0;
    }

    /// Move caret to end of text
    fn move_caret_end(&mut self) {
        self.caret_index = self.text.len();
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
        let font_size = cx.theme.typography.font_size;
        let line_height = cx.theme.typography.line_height;
        let padding_y = geom.padding_y;

        // Store font metrics for caret positioning (not for layout geometry)
        let metrics = cx.text_engine.font_metrics(font_size);
        self.ascent = metrics.ascent;
        self.descent = metrics.descent;

        // Height = padding * 2 + line_height (line_height defines UI geometry)
        let height = padding_y * 2.0 + line_height;

        let width = constraints.max_width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-101 Stage-4C: Update caret blink on every frame
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), 530);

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

        // Stage-4E: Use stored metrics from layout()
        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;
        let ascent = self.ascent;
        let descent = self.descent;

        // Stage-4G: baseline_y is where draw() places glyphs (not top)
        let text_x = rect.x + padding_x;
        let baseline_y = rect.y + padding_y + baseline_offset;

        // DEBUG: Vertical coordinate audit
        let caret_top_dbg = baseline_y - ascent;
        let caret_height_dbg = ascent + descent;
        println!("=== TEXTFIELD PAINT DEBUG ===");
        println!("rect.y          = {:.2}", rect.y);
        println!("padding_y       = {:.2}", padding_y);
        println!("baseline_offset = {:.2}", baseline_offset);
        println!(
            "baseline_y      = {:.2} (rect.y + padding_y + baseline_offset)",
            baseline_y
        );
        println!("ascent          = {:.2}", ascent);
        println!("descent         = {:.2}", descent);
        println!(
            "caret_top       = {:.2} (baseline_y - ascent)",
            caret_top_dbg
        );
        println!(
            "caret_height    = {:.2} (ascent + descent)",
            caret_height_dbg
        );
        println!(
            "text_draw_y     = {:.2} (passed to TextEngine::draw)",
            baseline_y
        );

        // Stage-5: Draw text or placeholder, compute caret X from caret_index
        let caret_x = if !self.text.is_empty() {
            let run = cx.text_engine.shape(&self.text, font_size);
            cx.text_engine
                .draw(&run, text_x, baseline_y, t.colors.text, cx.scene);

            // Stage-5: Compute caret X position from caret_index
            // Shape text up to caret_index to get width
            if self.caret_index == 0 {
                text_x
            } else if self.caret_index >= self.text.len() {
                text_x + run.width
            } else {
                // Shape substring to get width at caret position
                let prefix = &self.text[..self.caret_index];
                let prefix_run = cx.text_engine.shape(prefix, font_size);
                text_x + prefix_run.width
            }
        } else if !self.placeholder.is_empty() {
            let run = cx.text_engine.shape(&self.placeholder, font_size);
            let mut color = t.colors.placeholder;
            color.a = t.typography.placeholder_opacity;
            cx.text_engine
                .draw(&run, text_x, baseline_y, color, cx.scene);
            text_x
        } else {
            text_x
        };
        self.caret_pos.set(caret_x);

        // Caret aligned with text top (TextEngine::draw expects top Y)
        if self.focused && self.caret_visible.get() {
            let caret_top = baseline_y; // was: baseline_y - ascent
            let caret_height = ascent + descent;
            // DEBUG: Caret coordinate audit
            println!("=== CARET push_rect DEBUG ===");
            println!("caret_top       = {:.2} (baseline_y)", caret_top);
            println!("caret_height    = {:.2} (ascent + descent)", caret_height);
            cx.scene.push_rect(
                RectF::new(
                    self.caret_pos.get(),
                    caret_top,
                    t.typography.caret_thickness,
                    caret_height,
                ),
                t.colors.caret,
                3,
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
                    // Stage-5: Move caret to end on click (TODO: click-to-position later)
                    self.move_caret_end();
                    self.reset_caret_blink(cx);
                    true
                }
                // PointerUp, PointerMove handled by hover lifecycle
                _ => false,
            },
            // Stage-5: Keyboard event handling
            Event::Key(KeyEvent {
                key_code,
                is_down: true,
                ..
            }) if self.focused => {
                let handled = match key_code {
                    KeyCode::Left => {
                        self.move_caret_left();
                        true
                    }
                    KeyCode::Right => {
                        self.move_caret_right();
                        true
                    }
                    KeyCode::Home => {
                        self.move_caret_home();
                        true
                    }
                    KeyCode::End => {
                        self.move_caret_end();
                        true
                    }
                    KeyCode::Backspace => {
                        self.delete_backspace();
                        true
                    }
                    KeyCode::Delete => {
                        self.delete_forward();
                        true
                    }
                    _ => false,
                };
                if handled {
                    self.reset_caret_blink(cx);
                }
                handled
            }
            // Stage-5: Text input handling
            Event::Text(text_event) if self.focused => {
                self.insert_text_at_caret(&text_event.text);
                self.reset_caret_blink(cx);
                true
            }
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

    // RFC-HAL-101 Stage-4C: Request animation frames while focused (for caret blink)
    fn needs_animation(&self) -> bool {
        self.focused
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
