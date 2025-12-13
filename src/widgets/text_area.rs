// RFC-HAL-108: TextArea Widget — Multi-line plain text editor
//
// Reuses the editing substrate (editing.rs, editing_history.rs) and paragraph layout engine.
// Key differences from TextField:
// - Multi-line text with soft-wrap
// - Vertical scrolling via ScrollContainer
// - Per-line paint iteration
// - Multi-line selection painting
// - Up/Down arrow key navigation
// - Enter inserts newline

use crate::core::editing::{
    Selection, TextCursor, TextEditOp, WordBoundary, apply_edit_op, apply_insert_op, find_word_at,
    hit_test,
};
use crate::core::editing_history::{EditKind, EditSnapshot, UndoHistory};
use crate::core::event::{
    Event, EventPhase, ImeEvent, KeyCode, KeyEvent, PointerButton, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scroll_container::ScrollContainer;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::text_document::TextDocument;
use crate::widgets::text_layout_cache::TextLayoutCache;
use std::cell::{Cell, RefCell};

// ============================================================================
// TextAreaConfig
// ============================================================================

/// Configuration options for TextArea behavior.
pub struct TextAreaConfig {
    pub placeholder: Option<String>,
    pub is_read_only: bool,
    pub is_enabled: bool,
}

impl Default for TextAreaConfig {
    fn default() -> Self {
        Self {
            placeholder: None,
            is_read_only: false,
            is_enabled: true,
        }
    }
}

// ============================================================================
// TextAreaDragMode
// ============================================================================

/// Drag mode for pointer-based selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextAreaDragMode {
    None,
    Character { anchor: usize },
    Word { initial: WordBoundary },
}

impl Default for TextAreaDragMode {
    fn default() -> Self {
        Self::None
    }
}

// ============================================================================
// TextAreaState
// ============================================================================

/// Unified editing state for TextArea widget.
pub struct TextAreaState {
    pub document: TextDocument,
    pub cursor: TextCursor,
    pub selection: Selection,
    pub layout_cache: TextLayoutCache,
    pub scroll: RefCell<ScrollContainer>,
    pub drag_mode: TextAreaDragMode,
    pub undo_history: UndoHistory,
    pub ime_pre_composition_snapshot: Option<EditSnapshot>,
}

impl TextAreaState {
    pub fn new() -> Self {
        Self {
            document: TextDocument::new(),
            cursor: TextCursor::new(),
            selection: Selection::new(),
            layout_cache: TextLayoutCache::default(),
            scroll: RefCell::new(ScrollContainer::new()),
            drag_mode: TextAreaDragMode::None,
            undo_history: UndoHistory::new(),
            ime_pre_composition_snapshot: None,
        }
    }

    pub fn is_composing(&self) -> bool {
        self.ime_pre_composition_snapshot.is_some()
    }

    pub fn clear_composition(&mut self) {
        self.ime_pre_composition_snapshot = None;
    }
}

impl Default for TextAreaState {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// TextArea
// ============================================================================

/// Multi-line editable text widget.
///
/// Uses the same editing substrate as TextField but supports:
/// - Multiple lines with soft-wrap
/// - Vertical scrolling
/// - Up/Down arrow navigation
/// - Enter key for newlines
pub struct TextArea {
    id: WidgetInternalId,
    state: TextAreaState,
    focused: bool,
    hover: bool,
    last_blink_ms: Cell<u64>,
    caret_visible: Cell<bool>,
    config: TextAreaConfig,
    layout_dirty: Cell<bool>,
    // Cached metrics for paint (computed in layout)
    ascent: f32,
    descent: f32,
    // Widget rect (cached for event handling via Cell for interior mutability)
    widget_rect: Cell<RectF>,
}

impl TextArea {
    /// Padding inside the text area
    const PADDING: f32 = 8.0;
    /// Small margin so caret is not glued to edges
    const CARET_MARGIN: f32 = 4.0;

    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: TextAreaState::new(),
            focused: false,
            hover: false,
            last_blink_ms: Cell::new(0),
            caret_visible: Cell::new(false),
            config: TextAreaConfig::default(),
            layout_dirty: Cell::new(true),
            ascent: 0.0,
            descent: 0.0,
            widget_rect: Cell::new(RectF::zero()),
        }
    }

    fn update_caret_blink(&self, cx: &EventContext, blink_interval_ms: u64) {
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), blink_interval_ms);
    }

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
        let len = self.state.document.len();
        if self.state.cursor.pos > len {
            self.state.cursor.pos = len;
        }
    }

    // =========================================================================
    // Helpers
    // =========================================================================

    fn reset_caret_blink(&self, cx: &EventContext) {
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    fn capture_snapshot(&self) -> EditSnapshot {
        EditSnapshot::capture(
            self.state.document.text(),
            &self.state.cursor,
            &self.state.selection,
        )
    }

    fn record_edit(&mut self, before: EditSnapshot, kind: EditKind, timestamp_ms: u64) {
        let after = self.capture_snapshot();
        self.state
            .undo_history
            .record(before, after, kind, timestamp_ms);
    }

    fn perform_undo(&mut self, cx: &mut EventContext) -> bool {
        self.state.clear_composition();
        self.state.undo_history.resume();

        if let Some(snapshot) = self.state.undo_history.undo() {
            let snapshot = snapshot.clone();
            snapshot.restore(
                self.state.document.content_mut(),
                &mut self.state.cursor,
                &mut self.state.selection,
            );
            self.state.document.mark_modified();
            self.layout_dirty.set(true);
            cx.invalidate_layout();
            self.reset_caret_blink(cx);
            true
        } else {
            false
        }
    }

    fn perform_redo(&mut self, cx: &mut EventContext) -> bool {
        self.state.clear_composition();
        self.state.undo_history.resume();

        if let Some(snapshot) = self.state.undo_history.redo() {
            let snapshot = snapshot.clone();
            snapshot.restore(
                self.state.document.content_mut(),
                &mut self.state.cursor,
                &mut self.state.selection,
            );
            self.state.document.mark_modified();
            self.layout_dirty.set(true);
            cx.invalidate_layout();
            self.reset_caret_blink(cx);
            true
        } else {
            false
        }
    }

    /// Get text viewport rect from widget rect
    fn text_viewport(&self) -> RectF {
        let rect = self.widget_rect.get();
        RectF::new(
            rect.x + Self::PADDING,
            rect.y + Self::PADDING,
            (rect.width - Self::PADDING * 2.0).max(0.0),
            (rect.height - Self::PADDING * 2.0).max(0.0),
        )
    }

    /// Find the line index and x_logical for a given byte position
    fn caret_position(&self, byte_pos: usize) -> (usize, f32) {
        let boundaries = self.state.layout_cache.boundaries();
        for b in boundaries {
            if b.byte_start == byte_pos {
                return (b.line_index, b.x_logical);
            }
        }
        // Fallback to last boundary
        boundaries
            .last()
            .map(|b| (b.line_index, b.x_logical))
            .unwrap_or((0, 0.0))
    }

    /// Ensure caret is visible within viewport (vertical scrolling)
    fn ensure_caret_visible(&self) {
        // Auto-height mode: no vertical clipping, no scrolling
        // Early-return since viewport always encompasses full content
    }

    /// Get x_logical for selection start edge
    fn x_for_byte(&self, byte_idx: usize) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        for b in boundaries {
            if b.byte_start == byte_idx {
                return b.x_logical;
            }
        }
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// Get line_index for a byte position
    fn line_for_byte(&self, byte_idx: usize) -> usize {
        let boundaries = self.state.layout_cache.boundaries();
        for b in boundaries {
            if b.byte_start == byte_idx {
                return b.line_index;
            }
        }
        boundaries.last().map(|b| b.line_index).unwrap_or(0)
    }

    /// Get the x_logical of the end of a line (last cluster + advance)
    fn line_end_x(&self, line_index: usize) -> f32 {
        let lines = self.state.layout_cache.lines();
        lines.get(line_index).map(|l| l.width).unwrap_or(0.0)
    }
}

impl Default for TextArea {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TextArea {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Widget for TextArea {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        self.ascent = metrics.ascent;
        self.descent = metrics.descent;

        // Text viewport width (inside padding)
        let max_width = constraints.max_width;
        let text_width = (max_width - Self::PADDING * 2.0).max(0.0);

        let doc = &self.state.document;
        let doc_version = doc.version();

        // Configure cache
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.set_color(cx.theme.colors.text);

        // Rebuild if layout_dirty OR cache needs rebuild
        if self.layout_dirty.get() || cache.needs_rebuild(doc_version, text_width) {
            cache.rebuild(doc.text(), doc_version, text_width, cx.text_engine);
            self.layout_dirty.set(false);
        }

        // Compute content height
        let content_height = cache.content_height() + Self::PADDING * 2.0;

        // Widget size: constrained width, height based on content or constraint
        let width = constraints.max_width;
        let height = if constraints.max_height.is_finite() {
            constraints
                .max_height
                .min(content_height.max(constraints.min_height))
        } else {
            content_height.max(constraints.min_height)
        };

        // Update scroll container sizes
        {
            let mut scroll = self.state.scroll.borrow_mut();
            scroll.set_content_size(Size::new(text_width, cache.content_height()));
            scroll.set_viewport_size(Size::new(text_width, height - Self::PADDING * 2.0));
            scroll.clamp_target();
        }

        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Store rect for event handling (Cell provides interior mutability)
        self.widget_rect.set(rect);

        // Update scroll visual each frame
        self.state.scroll.borrow_mut().update_visual(0.016);

        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), 530);

        let t = cx.theme;
        let geom = t.geometry.text_field; // Reuse text_field geometry for now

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

        let font_size = t.typography.font_size;
        let text_viewport = self.text_viewport();
        let scroll_y = self.state.scroll.borrow().visual_offset().1;

        // Begin clip
        cx.scene.begin_clip(text_viewport, None);

        // Draw selection (before text, z-order 2)
        if self.focused && self.state.selection.anchor != self.state.selection.head {
            self.paint_selection(cx, text_viewport, scroll_y);
        }

        // Auto-height mode: no vertical clipping, no scrolling
        // Draw text line by line - all lines painted unconditionally
        let text = self.state.document.text();
        let lines = self.state.layout_cache.lines();

        if !text.is_empty() {
            let mut y_offset = 0.0_f32;
            for (_line_idx, line) in lines.iter().enumerate() {
                let line_top = y_offset - scroll_y;
                // Stage 3.1: Use line_top directly without adding baseline/ascent offset
                // The text engine draws glyphs relative to the given Y position
                // Matches caret positioning: both use line_top as the reference
                let baseline_y = text_viewport.y + line_top;

                // Draw each run in this line
                let mut run_x = 0.0_f32;
                for run in &line.runs {
                    // Shape the run text
                    let run_text = text.get(run.range.clone()).unwrap_or("");
                    if !run_text.is_empty() {
                        let glyph_run = cx.text_engine.shape(run_text, font_size);
                        cx.text_engine.draw(
                            &glyph_run,
                            text_viewport.x + run_x,
                            baseline_y,
                            run.style.color,
                            cx.scene,
                        );
                    }
                    run_x += run.width;
                }

                y_offset += line.height;
            }
        } else if let Some(ref placeholder) = self.config.placeholder {
            if !placeholder.is_empty() {
                // Stage 3.1: Same Y formula as text - no ascent offset
                let baseline_y = text_viewport.y;
                let run = cx.text_engine.shape(placeholder, font_size);
                let mut color = t.colors.placeholder;
                color.a = t.typography.placeholder_opacity;
                cx.text_engine
                    .draw(&run, text_viewport.x, baseline_y, color, cx.scene);
            }
        }

        // Auto-height mode: no vertical clipping, no scrolling
        // Draw caret unconditionally if focused
        if self.focused && self.caret_visible.get() {
            let (caret_line, caret_x) = self.caret_position(self.state.cursor.pos);
            let line_y = self.state.layout_cache.line_y(caret_line);
            let caret_top = text_viewport.y + line_y - scroll_y;
            let caret_height = self.ascent + self.descent;

            cx.scene.push_rect(
                RectF::new(
                    text_viewport.x + caret_x,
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
            Event::Pointer(pe) => {
                let _text_viewport = self.text_viewport();
                let scroll_y = self.state.scroll.borrow().visual_offset().1;

                match pe.kind {
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        cx.request_focus();
                        self.focused = true;
                        cx.capture_pointer(PointerButton::Primary);

                        // Hit test with proper multi-line support
                        let boundaries = self.state.layout_cache.boundaries();
                        let lines = self.state.layout_cache.lines();
                        let x_logical = pe.local_pos.0 - Self::PADDING;
                        let y_logical = pe.local_pos.1 - Self::PADDING + scroll_y;
                        let hit_pos = hit_test(boundaries, lines, x_logical, y_logical);

                        self.state.cursor.pos = hit_pos;
                        self.state.selection.anchor = hit_pos;
                        self.state.selection.head = hit_pos;
                        self.state.drag_mode = TextAreaDragMode::Character { anchor: hit_pos };

                        self.reset_caret_blink(cx);
                        true
                    }
                    PointerEventKind::Move => {
                        if let TextAreaDragMode::Character { anchor } = self.state.drag_mode {
                            let boundaries = self.state.layout_cache.boundaries();
                            let lines = self.state.layout_cache.lines();
                            let x_logical = pe.local_pos.0 - Self::PADDING;
                            let y_logical = pe.local_pos.1 - Self::PADDING + scroll_y;
                            let hit_pos = hit_test(boundaries, lines, x_logical, y_logical);

                            self.state.selection.anchor = anchor;
                            self.state.selection.head = hit_pos;
                            self.state.cursor.pos = hit_pos;

                            self.reset_caret_blink(cx);
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Up => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        self.state.drag_mode = TextAreaDragMode::None;
                        cx.release_pointer();
                        true
                    }
                    PointerEventKind::DoubleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        let boundaries = self.state.layout_cache.boundaries();
                        let lines = self.state.layout_cache.lines();
                        let text = self.state.document.text();
                        let x_logical = pe.local_pos.0 - Self::PADDING;
                        let y_logical = pe.local_pos.1 - Self::PADDING + scroll_y;
                        let hit_pos = hit_test(boundaries, lines, x_logical, y_logical);
                        let word = find_word_at(boundaries, text, hit_pos);

                        self.state.selection.anchor = word.start;
                        self.state.selection.head = word.end;
                        self.state.cursor.pos = word.end;
                        self.state.drag_mode = TextAreaDragMode::None;

                        self.reset_caret_blink(cx);
                        true
                    }
                    PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        // Triple-click: select entire line
                        let boundaries = self.state.layout_cache.boundaries();
                        let lines = self.state.layout_cache.lines();
                        let x_logical = pe.local_pos.0 - Self::PADDING;
                        let y_logical = pe.local_pos.1 - Self::PADDING + scroll_y;
                        let hit_pos = hit_test(boundaries, lines, x_logical, y_logical);

                        // Use line selection from substrate
                        let (sel, cursor) =
                            crate::core::editing::triple_click_selection(boundaries, hit_pos);
                        self.state.selection = sel;
                        self.state.cursor = cursor;
                        self.state.drag_mode = TextAreaDragMode::None;

                        self.reset_caret_blink(cx);
                        true
                    }
                    PointerEventKind::Scroll {
                        delta_x: _,
                        delta_y,
                    } => {
                        self.state
                            .scroll
                            .borrow_mut()
                            .scroll_by(0.0, -delta_y * 20.0);
                        true
                    }
                }
            }
            // Stage 0: ONLY handle arrow keys, ignore all modifiers
            Event::Key(KeyEvent {
                key_code,
                is_down: true,
                ..
            }) if self.focused => {
                let boundaries = self.state.layout_cache.boundaries();
                let mut cursor_moved = false;

                match key_code {
                    // Stage 0: Simple arrow key navigation only
                    KeyCode::Left => {
                        self.state.cursor.move_left(boundaries);
                        self.state.cursor.preferred_x = None; // Stage 1: reset on horizontal move
                        cursor_moved = true;
                    }
                    KeyCode::Right => {
                        self.state.cursor.move_right(boundaries);
                        self.state.cursor.preferred_x = None; // Stage 1: reset on horizontal move
                        cursor_moved = true;
                    }
                    // Stage 1: Column-preserving vertical navigation
                    //
                    // preferred_x lifetime:
                    //   - Set on first Up/Down if None
                    //   - Cleared on Left/Right (horizontal movement resets column intent)
                    //   - Preserved across consecutive Up/Down moves
                    //
                    // Why closest x instead of first boundary:
                    //   - First boundary always lands at column 0
                    //   - Closest x preserves visual column through short lines
                    KeyCode::Up => {
                        let (current_line, x) = self.caret_position(self.state.cursor.pos);
                        if self.state.cursor.preferred_x.is_none() {
                            self.state.cursor.preferred_x = Some(x);
                        }
                        let preferred = self.state.cursor.preferred_x.unwrap_or(x);
                        let target_line = if current_line > 0 {
                            current_line - 1
                        } else {
                            0
                        };
                        let mut best_pos: Option<usize> = None;
                        let mut best_dist = f32::MAX;
                        for b in boundaries {
                            if b.line_index == target_line {
                                let dist = (b.x_logical - preferred).abs();
                                if dist < best_dist {
                                    best_dist = dist;
                                    best_pos = Some(b.byte_start);
                                }
                            }
                        }
                        if let Some(pos) = best_pos {
                            self.state.cursor.pos = pos;
                        }
                        debug_assert!(
                            boundaries
                                .iter()
                                .any(|b| b.byte_start == self.state.cursor.pos)
                        );
                        cursor_moved = true;
                    }
                    KeyCode::Down => {
                        let lines = self.state.layout_cache.lines();
                        let last_line_index = if lines.is_empty() { 0 } else { lines.len() - 1 };
                        let (current_line, x) = self.caret_position(self.state.cursor.pos);
                        if self.state.cursor.preferred_x.is_none() {
                            self.state.cursor.preferred_x = Some(x);
                        }
                        let preferred = self.state.cursor.preferred_x.unwrap_or(x);
                        let target_line = if current_line < last_line_index {
                            current_line + 1
                        } else {
                            last_line_index
                        };
                        let mut best_pos: Option<usize> = None;
                        let mut best_dist = f32::MAX;
                        for b in boundaries {
                            if b.line_index == target_line {
                                let dist = (b.x_logical - preferred).abs();
                                if dist < best_dist {
                                    best_dist = dist;
                                    best_pos = Some(b.byte_start);
                                }
                            }
                        }
                        if let Some(pos) = best_pos {
                            self.state.cursor.pos = pos;
                        }
                        debug_assert!(
                            boundaries
                                .iter()
                                .any(|b| b.byte_start == self.state.cursor.pos)
                        );
                        cursor_moved = true;
                    }
                    // Stage 0: Disable Home/End for now
                    KeyCode::Home | KeyCode::End => {
                        // Do nothing in Stage 0
                    }
                    KeyCode::Enter => {
                        // Insert newline
                        let edit_kind = if self.state.selection.anchor != self.state.selection.head
                        {
                            EditKind::SelectionDelete
                        } else {
                            EditKind::Insert
                        };
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        apply_insert_op(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            "\n",
                        );
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        cx.invalidate_layout();
                        cursor_moved = true;
                    }
                    KeyCode::Backspace => {
                        let edit_kind = if self.state.selection.anchor != self.state.selection.head
                        {
                            EditKind::SelectionDelete
                        } else {
                            EditKind::Backspace
                        };
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        apply_edit_op(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            TextEditOp::Backspace,
                        );
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        cx.invalidate_layout();
                        cursor_moved = true;
                    }
                    KeyCode::Delete => {
                        let edit_kind = if self.state.selection.anchor != self.state.selection.head
                        {
                            EditKind::SelectionDelete
                        } else {
                            EditKind::Delete
                        };
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        apply_edit_op(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            TextEditOp::Delete,
                        );
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        cx.invalidate_layout();
                        cursor_moved = true;
                    }
                    _ => {}
                }

                if cursor_moved {
                    // Stage 0: Always collapse selection after cursor move
                    self.state.selection.anchor = self.state.cursor.pos;
                    self.state.selection.head = self.state.cursor.pos;
                    self.ensure_caret_visible();
                    self.reset_caret_blink(cx);
                }
                cursor_moved
            }
            Event::Text(text_event) if self.focused => {
                #[cfg(target_os = "macos")]
                let shortcut_mod = text_event.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = text_event.modifiers.ctrl;

                // Select All: Cmd/Ctrl + A
                if shortcut_mod && (text_event.text == "a" || text_event.text == "A") {
                    let text_len = self.state.document.len();
                    self.state.selection.anchor = 0;
                    self.state.selection.head = text_len;
                    self.state.cursor.pos = text_len;
                    self.reset_caret_blink(cx);
                    return true;
                }

                // Undo: Cmd/Ctrl + Z
                if shortcut_mod
                    && !text_event.modifiers.shift
                    && (text_event.text == "z" || text_event.text == "Z")
                {
                    self.perform_undo(cx);
                    self.ensure_caret_visible();
                    return true;
                }

                // Redo
                #[cfg(target_os = "macos")]
                {
                    if text_event.modifiers.meta
                        && text_event.modifiers.shift
                        && (text_event.text == "z" || text_event.text == "Z")
                    {
                        self.perform_redo(cx);
                        self.ensure_caret_visible();
                        return true;
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    if text_event.modifiers.ctrl
                        && (text_event.text == "y" || text_event.text == "Y")
                    {
                        self.perform_redo(cx);
                        self.ensure_caret_visible();
                        return true;
                    }
                    if text_event.modifiers.ctrl
                        && text_event.modifiers.shift
                        && (text_event.text == "z" || text_event.text == "Z")
                    {
                        self.perform_redo(cx);
                        self.ensure_caret_visible();
                        return true;
                    }
                }

                // Copy: Cmd/Ctrl + C
                if shortcut_mod && (text_event.text == "c" || text_event.text == "C") {
                    if self.state.selection.anchor != self.state.selection.head {
                        let sel_start = self.state.selection.anchor.min(self.state.selection.head);
                        let sel_end = self.state.selection.anchor.max(self.state.selection.head);
                        let text = self.state.document.text();
                        if let Some(selected_text) = text.get(sel_start..sel_end) {
                            cx.clipboard_set_text(selected_text);
                        }
                    }
                    return true;
                }

                // Cut: Cmd/Ctrl + X
                if shortcut_mod && (text_event.text == "x" || text_event.text == "X") {
                    if self.state.selection.anchor == self.state.selection.head {
                        return true;
                    }
                    let sel_start = self.state.selection.anchor.min(self.state.selection.head);
                    let sel_end = self.state.selection.anchor.max(self.state.selection.head);
                    let text = self.state.document.text();
                    if let Some(selected_text) = text.get(sel_start..sel_end) {
                        cx.clipboard_set_text(selected_text);
                    }
                    let before = self.capture_snapshot();
                    let timestamp = cx.frame_time_ms();
                    let boundaries = self.state.layout_cache.boundaries();
                    apply_edit_op(
                        self.state.document.content_mut(),
                        &mut self.state.selection,
                        &mut self.state.cursor,
                        boundaries,
                        TextEditOp::Delete,
                    );
                    self.record_edit(before, EditKind::Cut, timestamp);
                    self.state.document.mark_modified();
                    self.layout_dirty.set(true);
                    cx.invalidate_layout();
                    self.ensure_caret_visible();
                    self.reset_caret_blink(cx);
                    return true;
                }

                // Paste: Cmd/Ctrl + V (NO newline normalization for TextArea)
                if shortcut_mod && (text_event.text == "v" || text_event.text == "V") {
                    if let Some(clipboard_text) = cx.clipboard_get_text() {
                        if !clipboard_text.is_empty() {
                            let before = self.capture_snapshot();
                            let timestamp = cx.frame_time_ms();
                            let boundaries = self.state.layout_cache.boundaries();
                            apply_insert_op(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                                &clipboard_text,
                            );
                            self.record_edit(before, EditKind::Paste, timestamp);
                            self.state.document.mark_modified();
                            self.layout_dirty.set(true);
                            cx.invalidate_layout();
                            self.ensure_caret_visible();
                            self.reset_caret_blink(cx);
                        }
                    }
                    return true;
                }

                // Skip other modifier combos
                if text_event.modifiers.ctrl || text_event.modifiers.meta {
                    return false;
                }

                // Regular text input
                let edit_kind = if self.state.selection.anchor != self.state.selection.head {
                    EditKind::SelectionDelete
                } else {
                    EditKind::Insert
                };
                let before = self.capture_snapshot();
                let timestamp = cx.frame_time_ms();
                let boundaries = self.state.layout_cache.boundaries();
                apply_insert_op(
                    self.state.document.content_mut(),
                    &mut self.state.selection,
                    &mut self.state.cursor,
                    boundaries,
                    &text_event.text,
                );
                self.record_edit(before, edit_kind, timestamp);
                self.state.document.mark_modified();
                self.layout_dirty.set(true);
                cx.invalidate_layout();
                self.ensure_caret_visible();
                self.reset_caret_blink(cx);
                true
            }
            Event::Ime(ime_event) if self.focused => match ime_event {
                ImeEvent::PreEdit { text, cursor: _ } => {
                    if !self.state.is_composing() {
                        self.state.ime_pre_composition_snapshot = Some(self.capture_snapshot());
                        self.state.undo_history.suspend();
                    }
                    let _ = text;
                    self.reset_caret_blink(cx);
                    true
                }
                ImeEvent::Commit { text } => {
                    self.state.undo_history.resume();
                    let before = self
                        .state
                        .ime_pre_composition_snapshot
                        .take()
                        .unwrap_or_else(|| self.capture_snapshot());
                    let timestamp = cx.frame_time_ms();
                    let boundaries = self.state.layout_cache.boundaries();
                    apply_insert_op(
                        self.state.document.content_mut(),
                        &mut self.state.selection,
                        &mut self.state.cursor,
                        boundaries,
                        text,
                    );
                    self.record_edit(before, EditKind::ImeCommit, timestamp);
                    self.state.document.mark_modified();
                    self.layout_dirty.set(true);
                    cx.invalidate_layout();
                    self.ensure_caret_visible();
                    self.reset_caret_blink(cx);
                    true
                }
                ImeEvent::Cancel => {
                    self.state.clear_composition();
                    self.state.undo_history.resume();
                    self.reset_caret_blink(cx);
                    true
                }
            },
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
        self.focused || self.state.scroll.borrow().needs_animation()
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        self.caret_visible.set(true);
        self.last_blink_ms.set(cx.frame_time_ms());
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.caret_visible.set(false);
        self.state.drag_mode = TextAreaDragMode::None;
        self.state.clear_composition();
        self.state.undo_history.resume();
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.hover = true;
        self.update_caret_blink(cx, 530);
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        self.hover = false;
    }
}

// ============================================================================
// Selection Painting Helper
// ============================================================================

impl TextArea {
    /// Paint multi-line selection rects
    fn paint_selection(&self, cx: &mut PaintContext, text_viewport: RectF, scroll_y: f32) {
        let sel_start = self.state.selection.anchor.min(self.state.selection.head);
        let sel_end = self.state.selection.anchor.max(self.state.selection.head);

        if sel_start == sel_end {
            return;
        }

        let start_line = self.line_for_byte(sel_start);
        let end_line = self.line_for_byte(sel_end);

        let lines = self.state.layout_cache.lines();

        for line_idx in start_line..=end_line {
            let line = match lines.get(line_idx) {
                Some(l) => l,
                None => continue,
            };

            let line_y = self.state.layout_cache.line_y(line_idx);
            let rect_top = text_viewport.y + line_y - scroll_y;

            // Skip lines outside viewport
            if rect_top + line.height < 0.0 || rect_top > text_viewport.height {
                continue;
            }

            // Compute X range for this line's selection
            let (rect_left, rect_right) = if line_idx == start_line && line_idx == end_line {
                // Single line selection
                (self.x_for_byte(sel_start), self.x_for_byte(sel_end))
            } else if line_idx == start_line {
                // First line: from sel_start to end of line
                (self.x_for_byte(sel_start), self.line_end_x(line_idx))
            } else if line_idx == end_line {
                // Last line: from start of line to sel_end
                (0.0, self.x_for_byte(sel_end))
            } else {
                // Middle line: full line
                (0.0, self.line_end_x(line_idx))
            };

            let width = (rect_right - rect_left).max(0.0);
            if width > 0.0 {
                cx.scene.push_rect(
                    RectF::new(text_viewport.x + rect_left, rect_top, width, line.height),
                    cx.theme.colors.selection,
                    2,
                );
            }
        }
    }
}
