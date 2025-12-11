// RFC-HAL-101: TextField Widget
// RFC-HAL-105: Stage 1 — State Unification (Cleanup)

use crate::core::editing::{Selection, TextCursor, WordBoundary, hit_test_x_y};
use crate::core::event::{Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::text_engine::TextEngine;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::text_document::TextDocument;
use crate::widgets::text_layout_cache::TextLayoutCache;
use std::cell::Cell;

// ============================================================================
// TextFieldConfig
// ============================================================================

/// Configuration options for TextField behavior.
pub struct TextFieldConfig {
    pub placeholder: Option<String>,
    pub is_password: bool,
    pub select_all_on_focus: bool,
    pub commit_on_enter: bool,
    pub max_len_bytes: Option<usize>,
    pub is_read_only: bool,
    pub is_enabled: bool,
}

impl Default for TextFieldConfig {
    fn default() -> Self {
        Self {
            placeholder: None,
            is_password: false,
            select_all_on_focus: false,
            commit_on_enter: false,
            max_len_bytes: None,
            is_read_only: false,
            is_enabled: true,
        }
    }
}

// ============================================================================
// TextFieldDragMode
// ============================================================================

/// Drag mode for pointer-based selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextFieldDragMode {
    None,
    Character { anchor: usize },
    Word { initial: WordBoundary },
    Line { anchor_line: usize },
}

impl Default for TextFieldDragMode {
    fn default() -> Self {
        Self::None
    }
}

// ============================================================================
// TextFieldState
// ============================================================================

/// Unified editing state for TextField widget.
/// Contains only editing substrate state (document, cursor, selection, cache, scroll, drag).
pub struct TextFieldState {
    pub document: TextDocument,
    pub cursor: TextCursor,
    pub selection: Selection,
    pub layout_cache: TextLayoutCache,
    pub scroll_x: Cell<f32>,
    pub drag_mode: TextFieldDragMode,
}

impl TextFieldState {
    pub fn new() -> Self {
        Self {
            document: TextDocument::new(),
            cursor: TextCursor::new(),
            selection: Selection::new(),
            layout_cache: TextLayoutCache::default(),
            scroll_x: Cell::new(0.0),
            drag_mode: TextFieldDragMode::None,
        }
    }
}

impl Default for TextFieldState {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// TextField
// ============================================================================

/// Single-line editable text widget.
///
/// RFC-HAL-105 Stage 1: State unification complete.
/// Uses TextDocument, TextCursor, Selection from editing substrate.
pub struct TextField {
    id: WidgetInternalId,
    state: TextFieldState,
    focused: bool,
    hover: bool,
    last_blink_ms: Cell<u64>,
    caret_visible: Cell<bool>,
    config: TextFieldConfig,
    // Widget-level UI state (not editing substrate)
    pending_click_x: Cell<Option<f32>>,
    // Cached metrics for paint (computed in layout)
    ascent: f32,
    descent: f32,
}

impl TextField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: TextFieldState::new(),
            focused: false,
            hover: false,
            last_blink_ms: Cell::new(0),
            caret_visible: Cell::new(false),
            config: TextFieldConfig::default(),
            pending_click_x: Cell::new(None),
            ascent: 0.0,
            descent: 0.0,
        }
    }

    /// RFC-HAL-101 Stage-4: Update caret blink state using frame time.
    fn update_caret_blink(&self, cx: &EventContext, blink_interval_ms: u64) {
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), blink_interval_ms);
    }

    /// RFC-HAL-101 Stage-4C: Update caret blink from raw frame time.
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
        self.state.document.set_text(text);
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.config.placeholder = Some(placeholder.into());
        self
    }

    pub fn text(&self) -> &str {
        self.state.document.text()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.state.document.set_text(text);
        // Clamp cursor to valid range
        let len = self.state.document.len();
        if self.state.cursor.pos > len {
            self.state.cursor.pos = len;
        }
    }

    // =========================================================================
    // Text editing helpers (Stage 1: minimal changes for compilation)
    // =========================================================================

    /// Reset caret blink to visible
    fn reset_caret_blink(&self, cx: &EventContext) {
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    /// Insert text at caret position
    fn insert_text_at_caret(&mut self, s: &str) {
        let idx = self.state.cursor.pos;
        let text = self.state.document.content_mut();
        text.insert_str(idx, s);
        self.state.cursor.pos = idx + s.len();
        self.state.document.mark_modified();
    }

    /// Delete character before caret (Backspace)
    fn delete_backspace(&mut self) {
        let idx = self.state.cursor.pos;
        if idx == 0 {
            return;
        }
        // Find previous char boundary
        let text = self.state.document.text();
        let mut prev = 0;
        for (byte_idx, _) in text.char_indices() {
            if byte_idx >= idx {
                break;
            }
            prev = byte_idx;
        }
        let text = self.state.document.content_mut();
        text.drain(prev..idx);
        self.state.cursor.pos = prev;
        self.state.document.mark_modified();
    }

    /// Delete character at caret (Delete key)
    fn delete_forward(&mut self) {
        let idx = self.state.cursor.pos;
        let text_len = self.state.document.len();
        if idx >= text_len {
            return;
        }
        // Find next char boundary
        let text = self.state.document.text();
        let mut next = text_len;
        for (byte_idx, _) in text.char_indices() {
            if byte_idx > idx {
                next = byte_idx;
                break;
            }
        }
        let text = self.state.document.content_mut();
        text.drain(idx..next);
        self.state.document.mark_modified();
    }

    /// Move caret left by one character
    fn move_caret_left(&mut self) {
        let idx = self.state.cursor.pos;
        if idx == 0 {
            return;
        }
        let text = self.state.document.text();
        let mut prev = 0;
        for (byte_idx, _) in text.char_indices() {
            if byte_idx >= idx {
                break;
            }
            prev = byte_idx;
        }
        self.state.cursor.pos = prev;
    }

    /// Move caret right by one character
    fn move_caret_right(&mut self) {
        let idx = self.state.cursor.pos;
        let text = self.state.document.text();
        let text_len = text.len();
        if idx >= text_len {
            return;
        }
        let mut found = text_len;
        for (byte_idx, _) in text.char_indices() {
            if byte_idx > idx {
                found = byte_idx;
                break;
            }
        }
        self.state.cursor.pos = found;
    }

    /// Move caret to beginning of text
    fn move_caret_home(&mut self) {
        self.state.cursor.pos = 0;
    }

    /// Move caret to end of text
    fn move_caret_end(&mut self) {
        self.state.cursor.pos = self.state.document.len();
    }

    // =========================================================================
    // Scrolling helpers
    // =========================================================================

    /// Small margin so caret is not glued to edges
    const CARET_MARGIN: f32 = 4.0;

    /// Ensure caret is visible within text viewport.
    /// Uses Cell for scroll_x to allow mutation from &self context.
    fn ensure_caret_visible(
        &self,
        caret_idx: usize,
        font_size: f32,
        text_viewport: RectF,
        text_engine: &mut dyn TextEngine,
    ) {
        let text = self.state.document.text();
        let full_run = text_engine.shape(text, font_size);

        let text_start_x = text_viewport.x;
        let caret_x_raw = if caret_idx == 0 {
            text_start_x
        } else if caret_idx >= text.len() {
            text_start_x + full_run.width
        } else {
            let prefix = &text[..caret_idx];
            let prefix_run = text_engine.shape(prefix, font_size);
            text_start_x + prefix_run.width
        };

        let vis_min = text_viewport.x + Self::CARET_MARGIN;
        let vis_max = text_viewport.x + text_viewport.width - Self::CARET_MARGIN;

        let offset = self.state.scroll_x.get();
        let caret_x_scrolled = caret_x_raw - offset;

        let mut new_offset = offset;
        if caret_x_scrolled < vis_min {
            let delta = vis_min - caret_x_scrolled;
            new_offset = (offset - delta).max(0.0);
        } else if caret_x_scrolled > vis_max {
            let delta = caret_x_scrolled - vis_max;
            new_offset = offset + delta;
        }

        let max_offset = (full_run.width - text_viewport.width + Self::CARET_MARGIN * 2.0).max(0.0);
        if new_offset > max_offset {
            new_offset = max_offset;
        }

        self.state.scroll_x.set(new_offset);
    }

    /// Compute caret X position with scroll offset applied
    fn caret_x_scrolled(
        &self,
        caret_idx: usize,
        font_size: f32,
        text_viewport: RectF,
        text_engine: &mut dyn TextEngine,
    ) -> f32 {
        let text = self.state.document.text();
        let text_start_x = text_viewport.x;

        let caret_x_raw = if text.is_empty() || caret_idx == 0 {
            text_start_x
        } else if caret_idx >= text.len() {
            let run = text_engine.shape(text, font_size);
            text_start_x + run.width
        } else {
            let prefix = &text[..caret_idx];
            let prefix_run = text_engine.shape(prefix, font_size);
            text_start_x + prefix_run.width
        };

        caret_x_raw - self.state.scroll_x.get()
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

    #[cfg(debug_assertions)]
    fn debug_log_boundaries(&self, context: &str) {
        use std::env;

        if env::var("HAL_DEBUG_TEXTFIELD").is_err() {
            return;
        }

        let text = self.state.document.text();
        let boundaries = self.state.layout_cache.boundaries();

        eprintln!("[TF][{context}] text = {:?} (len = {})", text, text.len());
        eprintln!("  boundaries (up to 16):");
        for (i, b) in boundaries.iter().take(16).enumerate() {
            eprintln!(
                "    {:02}: [{}..{}] line={} x={}",
                i, b.byte_start, b.byte_end, b.line_index, b.x_logical
            );
        }
    }

    #[cfg(not(debug_assertions))]
    fn debug_log_boundaries(&self, _context: &str) {}

    /// Compute character index from click X position
    fn char_index_from_x(
        &self,
        click_x: f32,
        padding_x: f32,
        _font_size: f32,
        _text_engine: &mut dyn TextEngine,
    ) -> usize {
        let text = self.state.document.text();
        if text.is_empty() {
            return 0;
        }

        let boundaries = self.state.layout_cache.boundaries();
        if boundaries.is_empty() {
            // Fallback: no layout yet, behave like "start of text"
            return 0;
        }

        // Map click X into text space:
        //   - subtract left padding
        //   - add horizontal scroll offset
        let scroll_offset = self.state.scroll_x.get();
        let text_relative_x = click_x - padding_x + scroll_offset;

        // If clearly left of content → caret at start
        if text_relative_x <= 0.0 {
            return 0;
        }

        // Single-line TextField for now → y = 0.0 line-slot
        let byte_idx = hit_test_x_y(boundaries, text_relative_x, 0.0);

        // Ensure we never produce an index beyond the string
        byte_idx.min(text.len())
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
        let padding_x = geom.padding_x;

        let metrics = cx.text_engine.font_metrics(font_size);
        self.ascent = metrics.ascent;
        self.descent = metrics.descent;

        // Text viewport width (inside padding)
        let max_width = constraints.max_width;
        let text_width = (max_width - padding_x * 2.0).max(0.0);

        let doc = &self.state.document;
        let doc_version = doc.version();

        // Configure cache
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.set_color(cx.theme.colors.text); // use the main text color

        // Rebuild if needed
        if cache.needs_rebuild(doc_version, text_width) {
            cache.rebuild(doc.text(), doc_version, text_width, cx.text_engine);
        }

        debug_assert!(
            !cache.boundaries().is_empty(),
            "TextLayoutCache: no boundaries for TextField"
        );
        debug_assert!(
            !cache.lines().is_empty(),
            "TextLayoutCache: no lines for TextField"
        );

        #[cfg(debug_assertions)]
        self.debug_log_boundaries("layout");

        // Process pending click during layout (has &mut self)
        if let Some(click_x) = self.pending_click_x.get() {
            let new_idx = self.char_index_from_x(click_x, padding_x, font_size, cx.text_engine);
            self.state.cursor.pos = new_idx;
            self.pending_click_x.set(None);
        }

        let height = padding_y * 2.0 + line_height;
        let width = constraints.max_width;
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), 530);

        let t = cx.theme;
        let geom = t.geometry.text_field;

        // Border
        let border_color = if self.focused {
            t.colors.border_focused
        } else {
            t.colors.border
        };
        cx.scene
            .push_rounded_rect(rect, border_color, geom.radius, 0);

        // Background
        let bg_color = t.colors.surface;
        let inset_rect = RectF::new(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.width - 2.0,
            rect.height - 2.0,
        );
        cx.scene
            .push_rounded_rect(inset_rect, bg_color, (geom.radius - 1.0).max(0.0), 1);

        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;
        let ascent = self.ascent;
        let descent = self.descent;

        let text_viewport = self.text_viewport(rect, padding_x, padding_y);
        let baseline_y = text_viewport.y + baseline_offset;

        // Get current caret position
        let caret_idx = self.state.cursor.pos;

        // Ensure caret is visible (uses Cell for scroll_x)
        self.ensure_caret_visible(caret_idx, font_size, text_viewport, cx.text_engine);

        // Text X with scroll offset applied
        let text_x = text_viewport.x - self.state.scroll_x.get();

        // Begin clip
        cx.scene.begin_clip(text_viewport, None);

        // Draw text or placeholder
        let text = self.state.document.text();
        if !text.is_empty() {
            let run = cx.text_engine.shape(text, font_size);
            cx.text_engine
                .draw(&run, text_x, baseline_y, t.colors.text, cx.scene);
        } else if let Some(ref placeholder) = self.config.placeholder {
            if !placeholder.is_empty() {
                let run = cx.text_engine.shape(placeholder, font_size);
                let mut color = t.colors.placeholder;
                color.a = t.typography.placeholder_opacity;
                cx.text_engine
                    .draw(&run, text_viewport.x, baseline_y, color, cx.scene);
            }
        }

        // Caret
        let caret_x = self.caret_x_scrolled(caret_idx, font_size, text_viewport, cx.text_engine);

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

        // End clip
        cx.scene.end_clip();
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        self.update_caret_blink(cx, 530);

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    tracing::info!("TextField: PointerDown → requesting focus");
                    cx.request_focus();
                    self.focused = true;

                    // Store click X for deferred caret positioning (processed in layout)
                    self.pending_click_x.set(Some(pe.local_pos.0));

                    self.reset_caret_blink(cx);
                    true
                }
                _ => false,
            },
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

    fn focusable(&self) -> bool {
        self.config.is_enabled
    }

    fn needs_animation(&self) -> bool {
        self.focused
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        tracing::info!("TextField: on_focus");
        self.focused = true;
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_blur");
        self.focused = false;
        self.caret_visible.set(false);
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_enter");
        self.hover = true;
        self.update_caret_blink(cx, 530);
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_leave");
        self.hover = false;
    }
}
