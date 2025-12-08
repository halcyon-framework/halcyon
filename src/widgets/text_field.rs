// RFC-HAL-101: TextField Widget Stage-6
// Single-line scrolling and clipping

use crate::core::event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::text_engine::TextEngine;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::utils::math::{RectF, Size};
use std::cell::Cell;

/// Stage-6 TextField widget.
///
/// Displays text or placeholder with themed styling.
/// Proper hit-testing, focus/blur lifecycle, hover lifecycle.
/// Visible caret with blinking driven by frame_time_ms.
/// Real text editing with logical caret index.
/// Horizontal scrolling with clipping for overflow text.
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
    // Stage-6: Now Cell<usize> for deferred click-to-position in paint()
    caret_index: Cell<usize>,
    // Stage-6: Horizontal scroll offset for text and caret (logical pixels)
    text_offset_x: Cell<f32>,
    // Stage-6: Pending click X position for deferred caret positioning (needs text_engine)
    pending_click_x: Cell<Option<f32>>,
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
            caret_index: Cell::new(0),
            // Stage-6: No horizontal scroll initially
            text_offset_x: Cell::new(0.0),
            // Stage-6: No pending click
            pending_click_x: Cell::new(None),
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
        self.caret_index
            .set(self.caret_index.get().min(self.text.len()));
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
        let idx = self.caret_index.get();
        let mut buf = String::new();
        buf.push_str(&self.text[..idx]);
        buf.push_str(s);
        buf.push_str(&self.text[idx..]);
        self.text = buf;
        self.caret_index.set(idx + s.len());
    }

    /// Delete character before caret (Backspace)
    fn delete_backspace(&mut self) {
        let idx = self.caret_index.get();
        if idx == 0 {
            return;
        }
        // Find previous char boundary
        let mut prev = 0;
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx >= idx {
                break;
            }
            prev = byte_idx;
        }
        self.text.drain(prev..idx);
        self.caret_index.set(prev);
    }

    /// Delete character at caret (Delete key)
    fn delete_forward(&mut self) {
        let idx = self.caret_index.get();
        if idx >= self.text.len() {
            return;
        }
        // Find next char boundary
        let mut next = self.text.len();
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx > idx {
                next = byte_idx;
                break;
            }
        }
        self.text.drain(idx..next);
    }

    /// Move caret left by one character
    fn move_caret_left(&mut self) {
        let idx = self.caret_index.get();
        if idx == 0 {
            return;
        }
        let mut prev = 0;
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx >= idx {
                break;
            }
            prev = byte_idx;
        }
        self.caret_index.set(prev);
    }

    /// Move caret right by one character
    fn move_caret_right(&mut self) {
        let idx = self.caret_index.get();
        if idx >= self.text.len() {
            return;
        }
        let mut found = self.text.len();
        for (byte_idx, _) in self.text.char_indices() {
            if byte_idx > idx {
                found = byte_idx;
                break;
            }
        }
        self.caret_index.set(found);
    }

    /// Move caret to beginning of text
    fn move_caret_home(&mut self) {
        self.caret_index.set(0);
    }

    /// Move caret to end of text
    fn move_caret_end(&mut self) {
        self.caret_index.set(self.text.len());
    }

    // =========================================================================
    // Stage-6: Scrolling helpers
    // =========================================================================

    /// Small margin so caret is not glued to edges
    const CARET_MARGIN: f32 = 4.0;

    /// Ensure caret is visible within text viewport, adjusting text_offset_x as needed.
    /// Uses Cell for interior mutability so it can be called from paint(&self).
    fn ensure_caret_visible(
        &self,
        font_size: f32,
        text_viewport: RectF,
        text_engine: &mut dyn TextEngine,
    ) {
        // Shape full text to get total width
        let full_run = text_engine.shape(&self.text, font_size);

        // Compute raw caret X (before scroll offset)
        let text_start_x = text_viewport.x;
        let caret_idx = self.caret_index.get();
        let caret_x_raw = if caret_idx == 0 {
            text_start_x
        } else if caret_idx >= self.text.len() {
            text_start_x + full_run.width
        } else {
            let prefix = &self.text[..caret_idx];
            let prefix_run = text_engine.shape(prefix, font_size);
            text_start_x + prefix_run.width
        };

        // Visible band for caret (with margin)
        let vis_min = text_viewport.x + Self::CARET_MARGIN;
        let vis_max = text_viewport.x + text_viewport.width - Self::CARET_MARGIN;

        // Current scrolled caret position
        let offset = self.text_offset_x.get();
        let caret_x_scrolled = caret_x_raw - offset;

        // Adjust scroll if caret is outside visible band
        let mut new_offset = offset;
        if caret_x_scrolled < vis_min {
            let delta = vis_min - caret_x_scrolled;
            new_offset = (offset - delta).max(0.0);
        } else if caret_x_scrolled > vis_max {
            let delta = caret_x_scrolled - vis_max;
            new_offset = offset + delta;
        }

        // Clamp so we never scroll past end of text
        let max_offset = (full_run.width - text_viewport.width + Self::CARET_MARGIN * 2.0).max(0.0);
        if new_offset > max_offset {
            new_offset = max_offset;
        }

        self.text_offset_x.set(new_offset);
    }

    /// Compute caret X position with scroll offset applied
    fn caret_x_scrolled(
        &self,
        font_size: f32,
        text_viewport: RectF,
        text_engine: &mut dyn TextEngine,
    ) -> f32 {
        let text_start_x = text_viewport.x;
        let caret_idx = self.caret_index.get();

        let caret_x_raw = if self.text.is_empty() || caret_idx == 0 {
            text_start_x
        } else if caret_idx >= self.text.len() {
            let run = text_engine.shape(&self.text, font_size);
            text_start_x + run.width
        } else {
            let prefix = &self.text[..caret_idx];
            let prefix_run = text_engine.shape(prefix, font_size);
            text_start_x + prefix_run.width
        };

        caret_x_raw - self.text_offset_x.get()
    }

    /// Compute text viewport rect from widget rect and padding
    fn text_viewport(&self, rect: RectF, padding_x: f32, padding_y: f32) -> RectF {
        RectF::new(
            rect.x + padding_x,
            rect.y + padding_y,
            rect.width - padding_x * 2.0,
            rect.height - padding_y * 2.0,
        )
    }

    /// Stage-6: Compute character index from click X position (widget-local).
    /// Returns byte index into text where caret should be placed.
    fn char_index_from_x(
        &self,
        click_x: f32,
        padding_x: f32,
        font_size: f32,
        text_engine: &mut dyn TextEngine,
    ) -> usize {
        if self.text.is_empty() {
            return 0;
        }

        // Convert click X to text-relative X (accounting for scroll and padding)
        // click_x is widget-local, text starts at padding_x from widget left
        let scroll_offset = self.text_offset_x.get();
        let text_relative_x = click_x - padding_x + scroll_offset;

        if text_relative_x <= 0.0 {
            return 0;
        }

        // Find closest character boundary
        let mut best_index = 0;
        let mut prev_mid = 0.0;

        for (byte_idx, _) in self.text.char_indices() {
            let prefix = &self.text[..byte_idx];
            let prefix_run = text_engine.shape(prefix, font_size);
            let char_x = prefix_run.width;

            // Midpoint between previous char and this char
            let mid = (prev_mid + char_x) / 2.0;
            if text_relative_x < mid {
                return best_index;
            }

            prev_mid = char_x;
            best_index = byte_idx;
        }

        // Check if click is past the last character
        let full_run = text_engine.shape(&self.text, font_size);
        let last_mid = (prev_mid + full_run.width) / 2.0;
        if text_relative_x >= last_mid {
            return self.text.len();
        }

        best_index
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

        // Border - draw first (behind background)
        let border_color = if self.focused {
            t.colors.border_focused
        } else {
            t.colors.border
        };
        cx.scene
            .push_rounded_rect(rect, border_color, geom.radius, 0);

        // Background - inset by 1px for border effect
        let bg_color = t.colors.surface;
        let inset_rect = RectF::new(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.width - 2.0,
            rect.height - 2.0,
        );
        cx.scene
            .push_rounded_rect(inset_rect, bg_color, (geom.radius - 1.0).max(0.0), 1);

        // Stage-6: Compute text viewport and baseline
        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;
        let ascent = self.ascent;
        let descent = self.descent;

        let text_viewport = self.text_viewport(rect, padding_x, padding_y);
        let baseline_y = text_viewport.y + baseline_offset;

        // Stage-6: Process pending click-to-position (deferred from event handler)
        if let Some(click_x) = self.pending_click_x.get() {
            let new_idx = self.char_index_from_x(click_x, padding_x, font_size, cx.text_engine);
            self.caret_index.set(new_idx);
            self.pending_click_x.set(None);
        }

        // Stage-6: Ensure caret is visible (adjusts text_offset_x if needed)
        self.ensure_caret_visible(font_size, text_viewport, cx.text_engine);

        // Stage-6: Text X with scroll offset applied
        let text_x = text_viewport.x - self.text_offset_x.get();

        // Stage-6: Begin clip to text viewport
        cx.scene.begin_clip(text_viewport, None);

        // Stage-6: Draw text or placeholder with scrolling
        if !self.text.is_empty() {
            let run = cx.text_engine.shape(&self.text, font_size);
            cx.text_engine
                .draw(&run, text_x, baseline_y, t.colors.text, cx.scene);
        } else if !self.placeholder.is_empty() {
            let run = cx.text_engine.shape(&self.placeholder, font_size);
            let mut color = t.colors.placeholder;
            color.a = t.typography.placeholder_opacity;
            // Placeholder doesn't scroll
            cx.text_engine
                .draw(&run, text_viewport.x, baseline_y, color, cx.scene);
        }

        // Stage-6: Compute caret X with scroll offset
        let caret_x = self.caret_x_scrolled(font_size, text_viewport, cx.text_engine);
        self.caret_pos.set(caret_x);

        // Caret drawing (inside clip)
        if self.focused && self.caret_visible.get() {
            let caret_top = baseline_y;
            let caret_height = ascent + descent;
            cx.scene.push_rect(
                RectF::new(
                    caret_x,
                    caret_top,
                    t.typography.caret_thickness,
                    caret_height,
                ),
                t.colors.caret,
                3,
            );
        }

        // Stage-6: End clip
        cx.scene.end_clip();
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
                    // Stage-6: Store click X for deferred caret positioning (computed in paint)
                    self.pending_click_x.set(Some(pe.local_pos.0));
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
