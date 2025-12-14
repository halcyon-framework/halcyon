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
    Selection,
    TextCursor,
    TextEditOp,
    WordBoundary,
    apply_edit_op,
    apply_insert_op,
    // Ctrl variants (paragraph/block movement)
    ctrl_move_down,
    ctrl_move_down_select,
    ctrl_move_up,
    ctrl_move_up_select,
    find_word_at,
    hit_test,
    // Stage A+B: Canonical navigation functions (pure delegation)
    // No-modifier variants
    move_down,
    // Shift variants (selection extension)
    move_down_select,
    move_end,
    move_end_select,
    move_home,
    move_home_select,
    move_left_collapse,
    move_left_select,
    move_right_collapse,
    move_right_select,
    move_up,
    move_up_select,
    // Word navigation
    move_word_left,
    move_word_left_select,
    move_word_right,
    move_word_right_select,
};
use crate::core::editing_history::{EditKind, EditSnapshot, UndoHistory};
use crate::core::event::{
    Event, EventPhase, ImeEvent, KeyCode, KeyEvent, PointerButton, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::scroll_container::ScrollContainer;
use crate::core::text_edit_policy::{
    PolicyDecision, TextEditPolicy, TextEditingPolicy, decide_text_edit_policy,
};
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
    // RFC-HAL-109 Stage F: Single-line vs multi-line editing policy
    editing_policy: TextEditingPolicy,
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
    /// RFC-HAL-109 Stage F: Single-line mode uses huge width to prevent wrapping.
    const SINGLE_LINE_LAYOUT_WIDTH: f32 = 100_000.0;

    /// Get layout width based on editing policy.
    fn layout_width_for_policy(&self, constrained_width: f32) -> f32 {
        if self.editing_policy.single_line {
            Self::SINGLE_LINE_LAYOUT_WIDTH
        } else {
            constrained_width
        }
    }

    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: TextAreaState::new(),
            focused: false,
            hover: false,
            last_blink_ms: Cell::new(0),
            caret_visible: Cell::new(false),
            config: TextAreaConfig::default(),
            editing_policy: TextEditingPolicy::multi_line(),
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
    /// RFC-HAL-109 Stage C: Scroll-to-caret discipline
    fn ensure_caret_visible(&self) {
        let scroll = self.state.scroll.borrow();
        let viewport_height = scroll.viewport_size.height;
        let content_height = scroll.content_size.height;
        let scroll_y = scroll.target_offset().1;
        drop(scroll);

        // INV-C.BOUND3: No scroll when content fits
        if content_height <= viewport_height {
            return;
        }

        // Get caret position in S_content
        let (caret_line, _) = self.caret_position(self.state.cursor.pos);
        let caret_content_y = self.state.layout_cache.line_y(caret_line);
        let caret_height = self.ascent + self.descent;

        // Stage C visibility check in S_viewport
        let caret_viewport_top = caret_content_y - scroll_y;
        let caret_viewport_bottom = caret_viewport_top + caret_height;

        // INV-C.VIS1: Caret fully visible — do nothing
        if caret_viewport_top >= 0.0 && caret_viewport_bottom <= viewport_height {
            return;
        }

        // Compute new scroll position
        let new_scroll_y = if caret_viewport_top < 0.0 {
            // INV-C.ADJ3: Caret above viewport — scroll up
            caret_content_y
        } else {
            // INV-C.ADJ4: Caret below viewport — scroll down
            caret_content_y + caret_height - viewport_height
        };

        // INV-C.BOUND4: Clamp to valid range
        let max_scroll = (content_height - viewport_height).max(0.0);
        let clamped_scroll_y = new_scroll_y.clamp(0.0, max_scroll);

        // Mutate scroll_y (target offset only)
        self.state
            .scroll
            .borrow_mut()
            .set_target_offset((0.0, clamped_scroll_y));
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

        // RFC-HAL-109 Stage F: Get layout width from policy
        let layout_width = self.layout_width_for_policy(text_width);

        // Configure cache
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.set_color(cx.theme.colors.text);

        // Rebuild if layout_dirty OR cache needs rebuild
        if self.layout_dirty.get() || cache.needs_rebuild(doc_version, layout_width) {
            cache.rebuild(doc.text(), doc_version, layout_width, cx.text_engine);
            self.layout_dirty.set(false);

            // DEBUG: Post-rebuild validation
            #[cfg(debug_assertions)]
            {
                let boundaries = cache.boundaries();
                let cursor_pos = self.state.cursor.pos;
                let cursor_valid = boundaries.iter().any(|b| b.byte_start == cursor_pos);

                if !cursor_valid {
                    eprintln!(
                        "[TextArea Layout] ERROR: cursor.pos={} NOT in rebuilt boundaries! \
                         doc_len={}, boundary_count={}, valid_positions={:?}",
                        cursor_pos,
                        doc.len(),
                        boundaries.len(),
                        boundaries.iter().map(|b| b.byte_start).collect::<Vec<_>>()
                    );
                }

                debug_assert!(
                    cursor_valid,
                    "[TextArea Layout] cursor.pos={} not valid after rebuild! \
                     doc_len={}, boundaries={:?}",
                    cursor_pos,
                    doc.len(),
                    boundaries.iter().map(|b| b.byte_start).collect::<Vec<_>>()
                );
            }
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
                let _text_viewport = self.text_viewport();
                // INV-D.S2: Hit-test uses target_offset, not visual_offset
                let scroll_y = self.state.scroll.borrow().target_offset().1;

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
                        self.state.drag_mode = TextAreaDragMode::Character {
                            anchor: self.state.selection.anchor,
                        };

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
                        // RFC-HAL-109 Stage F: Policy-controlled vertical scroll
                        if self.editing_policy.allow_vertical_scroll {
                            self.state
                                .scroll
                                .borrow_mut()
                                .scroll_by(0.0, -delta_y * 20.0);
                            true
                        } else {
                            false
                        }
                    }
                }
            }
            // Stage A+B: Pure delegation to canonical navigation functions
            // NO custom logic - all navigation math lives in editing.rs
            // Modifier priority: Shift+Ctrl > Ctrl > Shift > None
            Event::Key(KeyEvent {
                key_code,
                is_down: true,
                modifiers,
                ..
            }) if self.focused => {
                let boundaries = self.state.layout_cache.boundaries();

                // DEBUG: Epoch validation - assert boundaries are fresh
                #[cfg(debug_assertions)]
                {
                    let doc_len = self.state.document.len();
                    let boundary_count = boundaries.len();
                    let cursor_in_bounds = boundaries
                        .iter()
                        .any(|b| b.byte_start == self.state.cursor.pos);

                    if self.layout_dirty.get() {
                        eprintln!(
                            "[TextArea DEBUG] WARNING: Key event with layout_dirty=true! \
                             doc_len={}, boundaries={}, cursor={}",
                            doc_len, boundary_count, self.state.cursor.pos
                        );
                    }

                    if !cursor_in_bounds {
                        eprintln!(
                            "[TextArea DEBUG] ERROR: cursor.pos={} NOT in boundaries! \
                             doc_len={}, boundary_count={}, valid_positions={:?}",
                            self.state.cursor.pos,
                            doc_len,
                            boundary_count,
                            boundaries.iter().map(|b| b.byte_start).collect::<Vec<_>>()
                        );
                    }
                }

                let mut cursor_moved = false;
                let shift = modifiers.shift;
                let ctrl = modifiers.ctrl;

                match (key_code, shift, ctrl) {
                    // ============================================================
                    // Shift+Ctrl: Block movement with selection extension
                    // RFC-HAL-109 Stage F: Policy-controlled vertical navigation
                    // ============================================================
                    (KeyCode::Up, true, true) if self.editing_policy.allow_vertical_navigation => {
                        ctrl_move_up_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Down, true, true)
                        if self.editing_policy.allow_vertical_navigation =>
                    {
                        ctrl_move_down_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }

                    // ============================================================
                    // Ctrl: Block movement (paragraph boundaries)
                    // RFC-HAL-109 Stage F: Policy-controlled vertical navigation
                    // ============================================================
                    (KeyCode::Up, false, true) if self.editing_policy.allow_vertical_navigation => {
                        ctrl_move_up(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Down, false, true)
                        if self.editing_policy.allow_vertical_navigation =>
                    {
                        ctrl_move_down(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }

                    // ============================================================
                    // Left/Right: Word navigation + character navigation
                    // Word-mod: Alt on macOS, Ctrl on non-macOS
                    // ============================================================
                    (KeyCode::Left, _, _) => {
                        let text = self.state.document.text();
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
                    (KeyCode::Right, _, _) => {
                        let text = self.state.document.text();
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

                    // ============================================================
                    // Shift: Selection extension (Up/Down/Home/End)
                    // RFC-HAL-109 Stage F: Policy-controlled vertical navigation
                    // ============================================================
                    (KeyCode::Up, true, false) if self.editing_policy.allow_vertical_navigation => {
                        move_up_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Down, true, false)
                        if self.editing_policy.allow_vertical_navigation =>
                    {
                        move_down_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Home, true, false) => {
                        move_home_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::End, true, false) => {
                        move_end_select(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }

                    // ============================================================
                    // No modifiers: Basic navigation (Up/Down/Home/End)
                    // Note: Left/Right handled above with word navigation
                    // RFC-HAL-109 Stage F: Policy-controlled vertical navigation
                    // ============================================================
                    (KeyCode::Up, false, false)
                        if self.editing_policy.allow_vertical_navigation =>
                    {
                        move_up(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Down, false, false)
                        if self.editing_policy.allow_vertical_navigation =>
                    {
                        move_down(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::Home, false, false) => {
                        move_home(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    (KeyCode::End, false, false) => {
                        move_end(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                        );
                        cursor_moved = true;
                    }
                    // ============================================================
                    // Editing keys (ignore modifiers for these)
                    // ============================================================
                    (KeyCode::Enter, _, _) if self.editing_policy.allow_newline => {
                        // RFC-HAL-109 Stage F: Policy-controlled newline insertion
                        // Insert newline

                        // DEBUG: Pre-Enter state capture
                        #[cfg(debug_assertions)]
                        let pre_doc_len = self.state.document.len();
                        #[cfg(debug_assertions)]
                        let pre_cursor_pos = self.state.cursor.pos;

                        // DEBUG: Assert cursor is valid before Enter
                        #[cfg(debug_assertions)]
                        {
                            let cursor_valid = boundaries
                                .iter()
                                .any(|b| b.byte_start == self.state.cursor.pos);
                            debug_assert!(
                                cursor_valid,
                                "[TextArea Enter] PRE: cursor.pos={} not in boundaries! \
                                 doc_len={}, boundaries={:?}",
                                self.state.cursor.pos,
                                self.state.document.len(),
                                boundaries.iter().map(|b| b.byte_start).collect::<Vec<_>>()
                            );
                        }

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

                        // DEBUG: Post-Enter assertions
                        #[cfg(debug_assertions)]
                        {
                            let post_doc_len = self.state.document.len();
                            let post_cursor_pos = self.state.cursor.pos;

                            debug_assert!(
                                post_doc_len == pre_doc_len + 1,
                                "[TextArea Enter] POST: doc_len did not increase by 1! \
                                 pre={}, post={}",
                                pre_doc_len,
                                post_doc_len
                            );

                            debug_assert!(
                                post_cursor_pos == pre_cursor_pos + 1,
                                "[TextArea Enter] POST: cursor did not advance by 1! \
                                 pre={}, post={}",
                                pre_cursor_pos,
                                post_cursor_pos
                            );

                            debug_assert!(
                                self.layout_dirty.get(),
                                "[TextArea Enter] POST: layout_dirty should be true!"
                            );

                            eprintln!(
                                "[TextArea Enter] OK: doc {} -> {}, cursor {} -> {}, layout_dirty=true",
                                pre_doc_len, post_doc_len, pre_cursor_pos, post_cursor_pos
                            );
                        }

                        cursor_moved = true;
                    }
                    (KeyCode::Backspace, _, _) => {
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
                    (KeyCode::Delete, _, _) => {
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
                    self.ensure_caret_visible();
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

                // Paste: Cmd/Ctrl + V
                // RFC-HAL-109 Stage F: Policy-controlled newline normalization
                if shortcut_mod && (text_event.text == "v" || text_event.text == "V") {
                    if let Some(mut clipboard_text) = cx.clipboard_get_text() {
                        if self.editing_policy.normalize_paste_newlines {
                            // Normalize line breaks for single-line mode
                            clipboard_text = clipboard_text.replace("\r\n", "\n");
                            clipboard_text = clipboard_text.replace('\r', "\n");
                            clipboard_text = clipboard_text.replace('\n', " ");
                        }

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

// ============================================================================
// Test Harness Primitives (RFC-HAL-109 Stage A)
// ============================================================================

#[cfg(any(test, feature = "test-harness"))]
use crate::core::editing::ClusterBoundary;

#[cfg(any(test, feature = "test-harness"))]
impl TextArea {
    /// Set focused state directly for testing.
    /// Does NOT call focus handlers or trigger side effects.
    pub fn set_focused_for_test(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Replace config for testing policy behavior.
    /// No validation, no derived state recomputation.
    pub fn set_config_for_test(&mut self, config: TextAreaConfig) {
        self.config = config;
    }

    /// Inject pre-built cluster boundaries for testing.
    /// Bypasses layout() entirely - writes directly to layout_cache.
    pub fn set_boundaries_for_test(&mut self, boundaries: Vec<ClusterBoundary>) {
        self.state.layout_cache.set_boundaries_for_test(boundaries);
    }

    /// Get cursor byte position for test assertions.
    /// Pure read-only access, no side effects (INV-H3).
    pub fn cursor_byte_pos_for_test(&self) -> usize {
        self.state.cursor.pos
    }

    /// Get selection range for test assertions.
    /// Returns (anchor, head) — anchor is where selection started, head is where cursor is.
    /// Pure read-only access, no side effects (INV-H3).
    pub fn selection_range_for_test(&self) -> (usize, usize) {
        (self.state.selection.anchor, self.state.selection.head)
    }

    /// Set cursor position directly for testing.
    pub fn set_cursor_for_test(&mut self, pos: usize) {
        self.state.cursor.pos = pos;
    }

    /// Set selection range directly for testing.
    /// Sets anchor and head, and moves cursor to head.
    pub fn set_selection_for_test(&mut self, anchor: usize, head: usize) {
        self.state.selection.anchor = anchor;
        self.state.selection.head = head;
        self.state.cursor.pos = head;
    }

    // ========================================================================
    // Stage C Test Harness: Scroll Introspection
    // ========================================================================

    /// Get current scroll_y (target offset) for test assertions.
    pub fn scroll_y_for_test(&self) -> f32 {
        self.state.scroll.borrow().target_offset().1
    }

    /// Set scroll container state for testing Stage C.
    /// Sets viewport_height, content_height, and scroll_y directly.
    pub fn set_scroll_state_for_test(
        &mut self,
        viewport_height: f32,
        content_height: f32,
        scroll_y: f32,
    ) {
        use crate::core::math::Size;
        let mut scroll = self.state.scroll.borrow_mut();
        scroll.set_viewport_size(Size::new(200.0, viewport_height));
        scroll.set_content_size(Size::new(200.0, content_height));
        scroll.set_target_offset((0.0, scroll_y));
    }

    /// Get line height for test calculations.
    pub fn line_height_for_test(&self) -> f32 {
        self.ascent + self.descent
    }

    /// Set line data for testing (needed for line_y calculations).
    pub fn set_lines_for_test(&mut self, line_count: usize, line_height: f32) {
        self.state
            .layout_cache
            .set_lines_for_test(line_count, line_height);
    }

    // ========================================================================
    // Stage D Test Harness: Paint Inspection
    // ========================================================================

    /// Get the clip rect (text_viewport) used for painting.
    /// INV-D.CLIP1: Clip rect equals viewport in S_layout.
    pub fn clip_rect_for_test(&self) -> crate::core::math::RectF {
        self.text_viewport()
    }

    /// Compute caret rect in S_layout coordinates for given visual scroll.
    /// Returns None if caret_visible is false.
    /// INV-D.CARET1-2: Caret geometry in S_content, transformed to S_layout.
    pub fn caret_rect_for_test(&self, scroll_y_visual: f32) -> Option<crate::core::math::RectF> {
        if !self.caret_visible.get() {
            return None;
        }
        let text_viewport = self.text_viewport();
        let (caret_line, caret_x) = self.caret_position(self.state.cursor.pos);
        let line_y = self.state.layout_cache.line_y(caret_line);
        let caret_top = text_viewport.y + line_y - scroll_y_visual;
        let caret_height = self.ascent + self.descent;
        Some(crate::core::math::RectF::new(
            text_viewport.x + caret_x,
            caret_top,
            2.0, // caret thickness (simplified)
            caret_height,
        ))
    }

    /// Compute selection rects in S_layout coordinates for given visual scroll.
    /// INV-D.SEL1-2: Selection rects in S_content, transformed to S_layout.
    pub fn selection_rects_for_test(&self, scroll_y_visual: f32) -> Vec<crate::core::math::RectF> {
        let sel_start = self.state.selection.anchor.min(self.state.selection.head);
        let sel_end = self.state.selection.anchor.max(self.state.selection.head);

        if sel_start == sel_end {
            return Vec::new();
        }

        let text_viewport = self.text_viewport();
        let start_line = self.line_for_byte(sel_start);
        let end_line = self.line_for_byte(sel_end);
        let lines = self.state.layout_cache.lines();

        let mut rects = Vec::new();

        for line_idx in start_line..=end_line {
            let line = match lines.get(line_idx) {
                Some(l) => l,
                None => continue,
            };

            let line_y = self.state.layout_cache.line_y(line_idx);
            let rect_top = text_viewport.y + line_y - scroll_y_visual;

            let (rect_left, rect_right) = if line_idx == start_line && line_idx == end_line {
                (self.x_for_byte(sel_start), self.x_for_byte(sel_end))
            } else if line_idx == start_line {
                (self.x_for_byte(sel_start), self.line_end_x(line_idx))
            } else if line_idx == end_line {
                (0.0, self.x_for_byte(sel_end))
            } else {
                (0.0, self.line_end_x(line_idx))
            };

            let width = (rect_right - rect_left).max(0.0);
            if width > 0.0 {
                rects.push(crate::core::math::RectF::new(
                    text_viewport.x + rect_left,
                    rect_top,
                    width,
                    line.height,
                ));
            }
        }

        rects
    }

    /// Get current visual scroll offset for testing.
    pub fn visual_scroll_y_for_test(&self) -> f32 {
        self.state.scroll.borrow().visual_offset().1
    }

    /// Set visual scroll offset directly for testing Stage D.
    /// Allows testing visual vs target separation without animation.
    pub fn set_visual_scroll_for_test(&mut self, scroll_y: f32) {
        self.state
            .scroll
            .borrow_mut()
            .set_visual_offset_for_test((0.0, scroll_y));
    }

    /// Force caret visible for paint tests.
    pub fn set_caret_visible_for_test(&mut self, visible: bool) {
        self.caret_visible.set(visible);
    }

    /// Set widget rect for geometry tests.
    pub fn set_widget_rect_for_test(&mut self, rect: crate::core::math::RectF) {
        self.widget_rect.set(rect);
    }
}
