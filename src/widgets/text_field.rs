// RFC-HAL-101: TextField Widget
// RFC-HAL-105: Stage 1 — State Unification (Cleanup)

use crate::core::editing::{
    Selection, TextCursor, TextEditOp, WordBoundary, apply_edit_op, apply_insert_op, find_word_at,
    hit_test_x_y, move_end, move_end_select, move_home, move_home_select, move_left_collapse,
    move_left_select, move_right_collapse, move_right_select, move_word_left,
    move_word_left_select, move_word_right, move_word_right_select,
};
use crate::core::editing_history::{EditKind, EditSnapshot, UndoHistory};
use crate::core::event::{
    Event, EventPhase, ImeEvent, KeyCode, KeyEvent, PointerButton, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::text_edit_policy::{
    PolicyDecision, TextEditPolicy, TextEditingPolicy, decide_text_edit_policy,
};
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
/// Contains only editing substrate state (document, cursor, selection, cache, scroll, drag, undo).
pub struct TextFieldState {
    pub document: TextDocument,
    pub cursor: TextCursor,
    pub selection: Selection,
    pub layout_cache: TextLayoutCache,
    pub scroll_x: Cell<f32>,
    pub drag_mode: TextFieldDragMode,
    /// RFC-HAL-055: Undo/redo history
    pub undo_history: UndoHistory,
    /// RFC-HAL-055 Stage 1.1: Snapshot before IME composition started (for atomic undo)
    pub ime_pre_composition_snapshot: Option<EditSnapshot>,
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
            undo_history: UndoHistory::new(),
            ime_pre_composition_snapshot: None,
        }
    }

    /// RFC-HAL-055 Stage 1.1: Check if IME composition is active.
    pub fn is_composing(&self) -> bool {
        self.ime_pre_composition_snapshot.is_some()
    }

    /// RFC-HAL-055 Stage 1.1: Clear IME composition state.
    pub fn clear_composition(&mut self) {
        self.ime_pre_composition_snapshot = None;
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
    // RFC-HAL-109 Stage F: Single-line vs multi-line editing policy
    editing_policy: TextEditingPolicy,
    // RFC-HAL-107: Layout dirty flag - set by editing events, cleared by layout()
    layout_dirty: Cell<bool>,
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
            editing_policy: TextEditingPolicy::single_line(),
            layout_dirty: Cell::new(true),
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

    // =========================================================================
    // RFC-HAL-055: Undo/Redo helpers
    // =========================================================================

    /// Capture current state as an EditSnapshot for undo/redo.
    fn capture_snapshot(&self) -> EditSnapshot {
        EditSnapshot::capture(
            self.state.document.text(),
            &self.state.cursor,
            &self.state.selection,
        )
    }

    /// Record an edit in undo history.
    ///
    /// Call this AFTER the mutation is complete, passing the before snapshot.
    fn record_edit(&mut self, before: EditSnapshot, kind: EditKind, timestamp_ms: u64) {
        let after = self.capture_snapshot();
        self.state
            .undo_history
            .record(before, after, kind, timestamp_ms);
    }

    /// Perform undo operation.
    ///
    /// Returns true if undo was performed, false if nothing to undo.
    /// RFC-HAL-055 Stage 1.1: Clears any active IME composition.
    fn perform_undo(&mut self, cx: &mut EventContext) -> bool {
        // RFC-HAL-055 Stage 1.1: Clear IME composition on undo
        self.state.clear_composition();
        self.state.undo_history.resume();

        if let Some(snapshot) = self.state.undo_history.undo() {
            // Clone to avoid borrow issues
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

    /// Perform redo operation.
    ///
    /// Returns true if redo was performed, false if nothing to redo.
    /// RFC-HAL-055 Stage 1.1: Clears any active IME composition.
    fn perform_redo(&mut self, cx: &mut EventContext) -> bool {
        // RFC-HAL-055 Stage 1.1: Clear IME composition on redo
        self.state.clear_composition();
        self.state.undo_history.resume();

        if let Some(snapshot) = self.state.undo_history.redo() {
            // Clone to avoid borrow issues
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

    // =========================================================================
    // Scrolling helpers
    // =========================================================================

    /// Small margin so caret is not glued to edges
    const CARET_MARGIN: f32 = 4.0;

    /// RFC-HAL-107: Single-line TextField uses huge width to prevent wrapping.
    /// Paragraph engine will never wrap at this width, ensuring single visual line.
    /// RFC-HAL-109 Stage F: Used when editing_policy.single_line is true.
    const SINGLE_LINE_LAYOUT_WIDTH: f32 = 100_000.0;

    /// Get layout width based on editing policy.
    fn layout_width_for_policy(&self, constrained_width: f32) -> f32 {
        if self.editing_policy.single_line {
            Self::SINGLE_LINE_LAYOUT_WIDTH
        } else {
            constrained_width
        }
    }

    /// RFC-HAL-107: Get caret x_logical from boundaries (no shaping)
    fn caret_x_from_boundaries(&self, caret_idx: usize) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        // Find boundary where byte_start == caret_idx
        for b in boundaries {
            if b.byte_start == caret_idx {
                return b.x_logical;
            }
        }
        // Fallback: if caret_idx not found, use sentinel (last boundary) x_logical
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// Get x_logical for selection start edge (left edge of first selected cluster).
    fn x_for_selection_start(&self, byte_idx: usize) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        for b in boundaries {
            if b.byte_start == byte_idx {
                return b.x_logical;
            }
        }
        // Fallback: sentinel
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// Get x_logical for selection end edge (right edge of last selected cluster).
    /// Returns the NEXT boundary's x_logical to include full glyph width.
    fn x_for_selection_end(&self, byte_idx: usize) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        // Find the boundary at byte_idx, then return the next boundary's x_logical
        for (i, b) in boundaries.iter().enumerate() {
            if b.byte_start == byte_idx {
                // Return next boundary's x_logical if it exists
                if let Some(next) = boundaries.get(i + 1) {
                    return next.x_logical;
                }
                // No next boundary - use this one (shouldn't happen for valid selection)
                return b.x_logical;
            }
        }
        // Fallback: sentinel
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// RFC-HAL-107: Get total text width from boundaries (sentinel's x_logical)
    fn text_width_from_boundaries(&self) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        // Sentinel is the last boundary on line 0 - its x_logical is the line width
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// Ensure caret is visible within text viewport.
    /// RFC-HAL-107: Uses boundary lookup instead of prefix-shaping.
    fn ensure_caret_visible(&self, caret_idx: usize, text_viewport: RectF) {
        let text_start_x = text_viewport.x;
        let caret_x_raw = text_start_x + self.caret_x_from_boundaries(caret_idx);
        let full_width = self.text_width_from_boundaries();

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

        let max_offset = (full_width - text_viewport.width + Self::CARET_MARGIN * 2.0).max(0.0);
        if new_offset > max_offset {
            new_offset = max_offset;
        }

        self.state.scroll_x.set(new_offset);
    }

    /// Compute caret X position with scroll offset applied
    /// RFC-HAL-107: Uses boundary lookup instead of prefix-shaping.
    fn caret_x_scrolled(&self, caret_idx: usize, text_viewport: RectF) -> f32 {
        let text_start_x = text_viewport.x;
        let caret_x_raw = text_start_x + self.caret_x_from_boundaries(caret_idx);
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

        // RFC-HAL-109 Stage F: Get layout width from policy
        let layout_width = self.layout_width_for_policy(text_width);

        // Configure cache
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.set_color(cx.theme.colors.text); // use the main text color

        // RFC-HAL-107: Rebuild if layout_dirty OR cache needs rebuild
        // layout_dirty is set by editing events in handle_event()
        if self.layout_dirty.get() || cache.needs_rebuild(doc_version, layout_width) {
            cache.rebuild(doc.text(), doc_version, layout_width, cx.text_engine);
            self.layout_dirty.set(false);
        }

        #[cfg(debug_assertions)]
        {
            let b = cache.boundaries();
            let t = doc.text();
            debug_assert!(
                b.len() >= 2 || t.is_empty(),
                "TextField layout cache must provide at least 2 boundaries (clusters + sentinel) for non-empty text"
            );
            if !t.is_empty() {
                debug_assert!(
                    b.last().unwrap().byte_start == t.len(),
                    "TextField cache sentinel must end at text.len()"
                );
            }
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

        // RFC-HAL-107: Ensure caret is visible (uses boundaries, not shaping)
        self.ensure_caret_visible(caret_idx, text_viewport);

        // Text X with scroll offset applied
        let text_x = text_viewport.x - self.state.scroll_x.get();

        // Begin clip
        cx.scene.begin_clip(text_viewport, None);

        // Draw selection highlight (before text, z-order 2)
        if self.focused && self.state.selection.anchor != self.state.selection.head {
            let sel_start = self.state.selection.anchor.min(self.state.selection.head);
            let sel_end = self.state.selection.anchor.max(self.state.selection.head);

            // Get x positions from boundaries (start = left edge, end = right edge of last glyph)
            let x0_logical = self.x_for_selection_start(sel_start);
            let x1_logical = self.x_for_selection_end(sel_end);

            // Clamp in logical space first
            let scroll_x = self.state.scroll_x.get();
            let visible_left = scroll_x;
            let visible_right = scroll_x + text_viewport.width;
            let clamped_x0 = x0_logical.max(visible_left).min(visible_right);
            let clamped_x1 = x1_logical.max(visible_left).min(visible_right);

            // Convert to widget space
            let left = text_viewport.x + clamped_x0 - scroll_x;
            let right = text_viewport.x + clamped_x1 - scroll_x;

            if right > left {
                // Selection rect matches text viewport vertically
                cx.scene.push_rect(
                    RectF::new(left, text_viewport.y, right - left, text_viewport.height),
                    t.colors.selection,
                    2,
                );
            }
        }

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

        // RFC-HAL-107: Caret position from boundaries
        let caret_x = self.caret_x_scrolled(caret_idx, text_viewport);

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

        // RFC-HAL-108 §13: Centralized policy enforcement (focused Key/Text only)
        if self.focused && matches!(event, Event::Key(_) | Event::Text(_)) {
            let policy = TextEditPolicy {
                enabled: self.config.is_enabled,
                read_only: self.config.is_read_only,
            };
            match decide_text_edit_policy(&policy, event) {
                PolicyDecision::Allow => {}
                PolicyDecision::DenyConsume => return true,
                PolicyDecision::DenyBubble => return false,
            }
        }

        match event {
            Event::Pointer(pe) => {
                const PADDING_X: f32 = 8.0; // Match layout padding

                match pe.kind {
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        cx.request_focus();
                        self.focused = true;

                        // Request pointer capture for drag
                        cx.capture_pointer(PointerButton::Primary);

                        // Immediate caret placement via hit-test
                        let boundaries = self.state.layout_cache.boundaries();
                        let scroll_x = self.state.scroll_x.get();
                        let x_logical = pe.local_pos.0 - PADDING_X + scroll_x;
                        let hit_pos = hit_test_x_y(boundaries, x_logical, 0.0);

                        // RFC-HAL-107 §6.7: Selection reset rules
                        self.state.cursor.pos = hit_pos;
                        self.state.cursor.preferred_x = None; // §6.7.3: click clears preferred_x
                        if pe.modifiers.shift {
                            // §6.7.2: Shift-click preserves anchor, moves head
                            self.state.selection.head = hit_pos;
                        } else {
                            // §6.7.1: Plain click collapses selection
                            self.state.selection.anchor = hit_pos;
                            self.state.selection.head = hit_pos;
                        }

                        // Start drag mode - use selection anchor for shift-click consistency
                        self.state.drag_mode = TextFieldDragMode::Character {
                            anchor: self.state.selection.anchor,
                        };

                        self.reset_caret_blink(cx);
                        true
                    }
                    PointerEventKind::Move => {
                        // Drag selection while button is held
                        if let TextFieldDragMode::Character { anchor } = self.state.drag_mode {
                            let boundaries = self.state.layout_cache.boundaries();
                            let scroll_x = self.state.scroll_x.get();
                            let x_logical = pe.local_pos.0 - PADDING_X + scroll_x;
                            let hit_pos = hit_test_x_y(boundaries, x_logical, 0.0);

                            // Update selection: anchor stays, head follows mouse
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
                        // End drag mode and release capture
                        self.state.drag_mode = TextFieldDragMode::None;
                        cx.release_pointer();
                        true
                    }
                    PointerEventKind::DoubleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        // Double-click: select word at click position
                        let boundaries = self.state.layout_cache.boundaries();
                        let text = self.state.document.text();
                        let scroll_x = self.state.scroll_x.get();
                        let x_logical = pe.local_pos.0 - PADDING_X + scroll_x;
                        let hit_pos = hit_test_x_y(boundaries, x_logical, 0.0);
                        let word = find_word_at(boundaries, text, hit_pos);

                        // Set selection to cover the word
                        self.state.selection.anchor = word.start;
                        self.state.selection.head = word.end;
                        self.state.cursor.pos = word.end;

                        // Don't start drag on double-click
                        self.state.drag_mode = TextFieldDragMode::None;

                        self.reset_caret_blink(cx);
                        true
                    }
                    PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        // Triple-click: select all (single-line TextField)
                        let text_len = self.state.document.len();
                        self.state.selection.anchor = 0;
                        self.state.selection.head = text_len;
                        self.state.cursor.pos = text_len;
                        self.state.drag_mode = TextFieldDragMode::None;
                        self.reset_caret_blink(cx);
                        true
                    }
                    _ => false,
                }
            }
            // RFC-HAL-107: Key handling via substrate (no char-based helpers)
            Event::Key(KeyEvent {
                key_code,
                modifiers,
                is_down: true,
                ..
            }) if self.focused => {
                let boundaries = self.state.layout_cache.boundaries();
                let mut cursor_moved = false;

                match key_code {
                    KeyCode::Left => {
                        let text = self.state.document.text();
                        // Word navigation: Option on macOS, Ctrl on other platforms
                        #[cfg(target_os = "macos")]
                        let word_mod = modifiers.alt;
                        #[cfg(not(target_os = "macos"))]
                        let word_mod = modifiers.ctrl;

                        if word_mod && modifiers.shift {
                            move_word_left_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                                text,
                            );
                        } else if word_mod {
                            move_word_left(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                                text,
                            );
                        } else if modifiers.shift {
                            move_left_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        } else {
                            move_left_collapse(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        }
                        cursor_moved = true;
                    }
                    KeyCode::Right => {
                        let text = self.state.document.text();
                        // Word navigation: Option on macOS, Ctrl on other platforms
                        #[cfg(target_os = "macos")]
                        let word_mod = modifiers.alt;
                        #[cfg(not(target_os = "macos"))]
                        let word_mod = modifiers.ctrl;

                        if word_mod && modifiers.shift {
                            move_word_right_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                                text,
                            );
                        } else if word_mod {
                            move_word_right(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                                text,
                            );
                        } else if modifiers.shift {
                            move_right_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        } else {
                            move_right_collapse(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        }
                        cursor_moved = true;
                    }
                    KeyCode::Home => {
                        if modifiers.shift {
                            move_home_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        } else {
                            move_home(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        }
                        cursor_moved = true;
                    }
                    KeyCode::End => {
                        if modifiers.shift {
                            move_end_select(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        } else {
                            move_end(
                                &mut self.state.cursor,
                                &mut self.state.selection,
                                boundaries,
                            );
                        }
                        cursor_moved = true;
                    }
                    KeyCode::Backspace => {
                        // RFC-HAL-055: Determine edit kind based on selection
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
                        // RFC-HAL-055: Determine edit kind based on selection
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
                    self.reset_caret_blink(cx);
                }
                cursor_moved
            }
            // RFC-HAL-107: Text input via substrate
            Event::Text(text_event) if self.focused => {
                // Clipboard and selection shortcuts: Cmd (macOS) or Ctrl (Windows/Linux)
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

                // RFC-HAL-055: Undo - Cmd/Ctrl + Z (without Shift)
                if shortcut_mod
                    && !text_event.modifiers.shift
                    && (text_event.text == "z" || text_event.text == "Z")
                {
                    self.perform_undo(cx);
                    return true;
                }

                // RFC-HAL-055: Redo - Shift+Cmd+Z (macOS) or Ctrl+Y / Ctrl+Shift+Z (Windows/Linux)
                #[cfg(target_os = "macos")]
                {
                    if text_event.modifiers.meta
                        && text_event.modifiers.shift
                        && (text_event.text == "z" || text_event.text == "Z")
                    {
                        self.perform_redo(cx);
                        return true;
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    // Ctrl+Y or Ctrl+Shift+Z
                    if text_event.modifiers.ctrl
                        && (text_event.text == "y" || text_event.text == "Y")
                    {
                        self.perform_redo(cx);
                        return true;
                    }
                    if text_event.modifiers.ctrl
                        && text_event.modifiers.shift
                        && (text_event.text == "z" || text_event.text == "Z")
                    {
                        self.perform_redo(cx);
                        return true;
                    }
                }

                // RFC-HAL-056: Copy - Cmd/Ctrl + C
                if shortcut_mod && (text_event.text == "c" || text_event.text == "C") {
                    // Only copy if there's a selection
                    if self.state.selection.anchor != self.state.selection.head {
                        let sel_start = self.state.selection.anchor.min(self.state.selection.head);
                        let sel_end = self.state.selection.anchor.max(self.state.selection.head);
                        let text = self.state.document.text();
                        // Safe slice using get() to handle UTF-8 boundaries
                        if let Some(selected_text) = text.get(sel_start..sel_end) {
                            cx.clipboard_set_text(selected_text);
                        }
                    }
                    return true;
                }

                // RFC-HAL-056: Cut - Cmd/Ctrl + X
                if shortcut_mod && (text_event.text == "x" || text_event.text == "X") {
                    // No selection → do nothing
                    if self.state.selection.anchor == self.state.selection.head {
                        return true;
                    }
                    // Copy selected text to clipboard
                    let sel_start = self.state.selection.anchor.min(self.state.selection.head);
                    let sel_end = self.state.selection.anchor.max(self.state.selection.head);
                    let text = self.state.document.text();
                    if let Some(selected_text) = text.get(sel_start..sel_end) {
                        cx.clipboard_set_text(selected_text);
                    }
                    // RFC-HAL-055: Record before snapshot
                    let before = self.capture_snapshot();
                    let timestamp = cx.frame_time_ms();
                    // Delete selection via substrate
                    let boundaries = self.state.layout_cache.boundaries();
                    apply_edit_op(
                        self.state.document.content_mut(),
                        &mut self.state.selection,
                        &mut self.state.cursor,
                        boundaries,
                        TextEditOp::Delete,
                    );
                    // RFC-HAL-055: Record cut (atomic, never merges)
                    self.record_edit(before, EditKind::Cut, timestamp);
                    self.state.document.mark_modified();
                    self.layout_dirty.set(true);
                    cx.invalidate_layout();
                    self.reset_caret_blink(cx);
                    return true;
                }

                // RFC-HAL-056: Paste - Cmd/Ctrl + V
                if shortcut_mod && (text_event.text == "v" || text_event.text == "V") {
                    if let Some(mut clipboard_text) = cx.clipboard_get_text() {
                        // RFC-HAL-109 Stage F: Policy-controlled newline normalization
                        if self.editing_policy.normalize_paste_newlines {
                            // Normalize line breaks for single-line TextField
                            // Replace \r\n -> \n, then \r -> \n, then \n -> space
                            clipboard_text = clipboard_text.replace("\r\n", "\n");
                            clipboard_text = clipboard_text.replace('\r', "\n");
                            clipboard_text = clipboard_text.replace('\n', " ");
                        }

                        if !clipboard_text.is_empty() {
                            // RFC-HAL-055: Record before snapshot
                            let before = self.capture_snapshot();
                            let timestamp = cx.frame_time_ms();
                            let boundaries = self.state.layout_cache.boundaries();
                            // Delete selection first if any, then insert
                            apply_insert_op(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                                &clipboard_text,
                            );
                            // RFC-HAL-055: Record paste (atomic, never merges)
                            self.record_edit(before, EditKind::Paste, timestamp);
                            self.state.document.mark_modified();
                            self.reset_caret_blink(cx);
                            self.layout_dirty.set(true);
                            cx.invalidate_layout();
                        }
                    }
                    return true;
                }

                // Skip text insertion for other modifier combos
                if text_event.modifiers.ctrl || text_event.modifiers.meta {
                    return false;
                }

                // RFC-HAL-055: Determine edit kind - typing over selection is atomic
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
                // RFC-HAL-055: Record insert (may merge with previous inserts)
                self.record_edit(before, edit_kind, timestamp);
                self.state.document.mark_modified();
                self.reset_caret_blink(cx);
                // RFC-HAL-107: Mark layout dirty so cache rebuilds with fresh boundaries
                self.layout_dirty.set(true);
                // RFC-HAL-026: Tell widget tree to re-run layout
                cx.invalidate_layout();
                true
            }
            // RFC-HAL-055 Stage 1.1: IME composition events
            Event::Ime(ime_event) if self.focused => {
                match ime_event {
                    ImeEvent::PreEdit { text, cursor: _ } => {
                        // First PreEdit: capture snapshot and suspend history
                        if !self.state.is_composing() {
                            self.state.ime_pre_composition_snapshot = Some(self.capture_snapshot());
                            self.state.undo_history.suspend();
                        }
                        // Visual-only update: replace any existing pre-edit with new
                        // (For Stage 1, we just track state; visual rendering is TODO)
                        let _ = text; // Acknowledge pre-edit text
                        self.reset_caret_blink(cx);
                        true
                    }
                    ImeEvent::Commit { text } => {
                        // Resume history recording
                        self.state.undo_history.resume();

                        // Get the before snapshot (from pre-composition or current)
                        let before = self
                            .state
                            .ime_pre_composition_snapshot
                            .take()
                            .unwrap_or_else(|| self.capture_snapshot());
                        let timestamp = cx.frame_time_ms();

                        // Insert the committed text
                        let boundaries = self.state.layout_cache.boundaries();
                        apply_insert_op(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            text,
                        );

                        // Record as atomic ImeCommit (never merges)
                        self.record_edit(before, EditKind::ImeCommit, timestamp);
                        self.state.document.mark_modified();
                        self.reset_caret_blink(cx);
                        self.layout_dirty.set(true);
                        cx.invalidate_layout();
                        true
                    }
                    ImeEvent::Cancel => {
                        // Discard composition, resume history, no transaction
                        self.state.clear_composition();
                        self.state.undo_history.resume();
                        self.reset_caret_blink(cx);
                        true
                    }
                }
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
        // Clear drag mode on blur
        self.state.drag_mode = TextFieldDragMode::None;
        // RFC-HAL-055 Stage 1.1: Clear IME composition on blur
        self.state.clear_composition();
        self.state.undo_history.resume();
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
