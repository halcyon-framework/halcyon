// SPEC-HAL-101: TextField Widget
// SPEC-HAL-105: Stage 1 — State Unification (Cleanup)
//
// ============================================================================
// HORIZONTAL FOCUS VISIBILITY INVARIANTS (SPEC-HAL-109 Stage H.1)
// ============================================================================
//
// INV-H.VIS1 — Focus X visibility:
//   After any cursor/selection change, focus target must be fully visible:
//   focus_x ∈ [scroll_x + margin, scroll_x + viewport_width - margin - target_w]
//
// INV-H.VIS2 — Idempotence:
//   Calling ensure repeatedly with unchanged focus target must not change scroll_x.
//
// INV-H.VIS3 — Monotonicity:
//   Focus moves right → scroll_x may only increase or stay.
//   Focus moves left → scroll_x may only decrease or stay.
//
// INV-H.VIS4 — No overscroll:
//   scroll_x ∈ [0, max(0, content_width - viewport_width)]
//
// INV-H.FOCUS1 — Single focus target:
//   selection active → selection.head
//   else → caret (cursor.pos)
//   All logic uses focus_target_content_x() exclusively.
//
// ============================================================================

use crate::core::editing::{Selection, TextCursor, WordBoundary, find_word_at, hit_test_x_y};
use crate::core::editing_history::{EditKind, EditSnapshot, UndoHistory};
use crate::core::event::{
    Event, EventPhase, ImeEvent, KeyCode, KeyEvent, KeyboardAuthorityMode, PointerButton,
    PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size, snap_to_physical};
use crate::core::paint::{RoundedCorners, TextBackgroundSpan};
use crate::core::paragraph::TextAlign;
use crate::core::text_edit_delegate as delegate;
use crate::core::text_edit_policy::{
    PolicyDecision, TextEditPolicy, TextEditingPolicy, decide_text_edit_policy,
};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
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
    pub scroll_x: f32, // SPEC-HAL-141: Layout-owned, no Cell (mutated only in layout/event phase)
    pub drag_mode: TextFieldDragMode,
    /// SPEC-HAL-055: Undo/redo history
    pub undo_history: UndoHistory,
    /// SPEC-HAL-055 Stage 1.1: Snapshot before IME composition started (for atomic undo)
    pub ime_pre_composition_snapshot: Option<EditSnapshot>,
}

impl TextFieldState {
    pub fn new() -> Self {
        Self {
            document: TextDocument::new(),
            cursor: TextCursor::new(),
            selection: Selection::new(),
            layout_cache: TextLayoutCache::default(),
            scroll_x: 0.0,
            drag_mode: TextFieldDragMode::None,
            undo_history: UndoHistory::new(),
            ime_pre_composition_snapshot: None,
        }
    }

    /// SPEC-HAL-055 Stage 1.1: Check if IME composition is active.
    pub fn is_composing(&self) -> bool {
        self.ime_pre_composition_snapshot.is_some()
    }

    /// SPEC-HAL-055 Stage 1.1: Clear IME composition state.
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
/// SPEC-HAL-105 Stage 1: State unification complete.
/// Uses TextDocument, TextCursor, Selection from editing substrate.
pub struct TextField {
    id: WidgetInternalId,
    state: TextFieldState,
    focused: bool,
    hover: bool,
    /// SPEC-HAL-159: Visual-only blink state. Mutated during paint with AllowPaintMutationGuard.
    blink_last_ms: Cell<u64>,
    /// SPEC-HAL-159: Visual-only blink state. Mutated during paint with AllowPaintMutationGuard.
    blink_caret_visible: Cell<bool>,
    config: TextFieldConfig,
    // SPEC-HAL-109 Stage F: Single-line vs multi-line editing policy
    editing_policy: TextEditingPolicy,
    // SPEC-HAL-107: Layout dirty flag - set by editing events, cleared by layout()
    layout_dirty: Cell<bool>,
    // Cached metrics for paint (computed in layout)
    ascent: f32,
    descent: f32,
    // Cached geometry from theme (synced in layout for event handler use)
    padding_x: f32,
    // INV-TEXT-GEOM-PHASE: Last layout width for synchronous rebuild
    last_layout_width: f32,
    // When true, skip painting background/border (hosted inside ComboBox or similar)
    embedded: bool,
    /// Called when Enter is pressed during editing.
    on_submit: Option<Box<dyn FnMut(&str)>>,
    /// Called when Escape is pressed during editing.
    on_cancel: Option<Box<dyn FnMut()>>,
    /// When true, TextField enters capture mode on first layout.
    /// Used by PropertyEditor to auto-activate on mount.
    start_captured: bool,
    /// Character filter. When set, only characters passing this
    /// filter are inserted. Others are silently consumed.
    input_filter: Option<Box<dyn Fn(char) -> bool>>,
    /// Called after every text mutation (typing, delete, paste, undo).
    /// Receives the current text content.
    on_change: Option<Box<dyn FnMut(&str)>>,
    /// When true, on_capture_enter selects all text.
    /// Used by filter TextFields where re-entering the field
    /// should select existing text for easy overwrite.
    select_all_on_capture: bool,
    /// After on_submit fires, redirect focus to this widget.
    on_submit_redirect: Option<TreeWidgetId>,
    /// After on_cancel/on_capture_escape fires, redirect focus to this widget.
    on_escape_redirect: Option<TreeWidgetId>,
    /// Text alignment within the viewport. Default: Left.
    /// Center and Right only apply when text is shorter than
    /// the viewport. When text overflows (scrolling active),
    /// alignment is ignored — text is always left-anchored
    /// with scroll offset.
    text_align: TextAlign,
    /// Cached paint rect width for hit-test alignment in handle_event.
    cached_paint_rect_width: Cell<f32>,
    /// Set true before `on_submit` fires and `release_keyboard_capture` is
    /// called from the Enter handler. Read by `on_capture_leave` to skip
    /// firing `on_cancel` on the commit path (avoiding double-dispatch).
    /// Cleared at the end of `on_capture_leave`. Same shape as ComboBox's
    /// `committed_latch` guard. SPEC-HAL-328 §3.2: capture release is the
    /// framework's domain; this flag only disambiguates the cause for the
    /// consumer-facing callback.
    commit_pending: bool,
}

impl TextField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: TextFieldState::new(),
            focused: false,
            hover: false,
            blink_last_ms: Cell::new(0),
            blink_caret_visible: Cell::new(false),
            config: TextFieldConfig::default(),
            editing_policy: TextEditingPolicy::single_line(),
            layout_dirty: Cell::new(true),
            ascent: 0.0,
            descent: 0.0,
            padding_x: 6.0, // Default Regular density padding_x, synced from theme in layout()
            last_layout_width: Self::SINGLE_LINE_LAYOUT_WIDTH, // INV-TEXT-GEOM-PHASE
            embedded: false,
            on_submit: None,
            on_cancel: None,
            start_captured: false,
            input_filter: None,
            on_change: None,
            select_all_on_capture: false,
            on_submit_redirect: None,
            on_escape_redirect: None,
            text_align: TextAlign::Left,
            cached_paint_rect_width: Cell::new(0.0),
            commit_pending: false,
        }
    }

    /// Set text alignment within the viewport. Default: Left.
    pub fn with_text_align(mut self, align: TextAlign) -> Self {
        self.text_align = align;
        self
    }

    pub fn set_on_submit<F: FnMut(&str) + 'static>(&mut self, f: F) {
        self.on_submit = Some(Box::new(f));
    }

    pub fn set_on_cancel<F: FnMut() + 'static>(&mut self, f: F) {
        self.on_cancel = Some(Box::new(f));
    }

    /// Start in capture mode (caret visible, typing active) on mount.
    pub fn set_start_captured(&mut self, v: bool) {
        self.start_captured = v;
    }

    /// Set a character filter for text input.
    ///
    /// Only characters where `filter(ch)` returns true are inserted.
    /// Others are silently consumed.
    pub fn set_input_filter<F: Fn(char) -> bool + 'static>(&mut self, filter: F) {
        self.input_filter = Some(Box::new(filter));
    }

    /// Set a callback that fires after every text mutation.
    ///
    /// Called after typing, deletion, paste, and undo/redo.
    /// Receives the current text content.
    pub fn set_on_change<F: FnMut(&str) + 'static>(&mut self, f: F) {
        self.on_change = Some(Box::new(f));
    }

    /// When true, entering Capture mode selects all text.
    pub fn set_select_all_on_capture(&mut self, v: bool) {
        self.select_all_on_capture = v;
    }

    /// After Enter commits, redirect focus to this widget.
    pub fn set_on_submit_redirect(&mut self, target: TreeWidgetId) {
        self.on_submit_redirect = Some(target);
    }

    /// After Escape cancels, redirect focus to this widget.
    pub fn set_on_escape_redirect(&mut self, target: TreeWidgetId) {
        self.on_escape_redirect = Some(target);
    }

    /// Fire the on_change callback with the current text.
    fn fire_on_change(&mut self) {
        if let Some(cb) = &mut self.on_change {
            cb(self.state.document.text());
        }
    }

    /// SPEC-HAL-101 Stage-4: Update caret blink state using frame time.
    fn update_caret_blink(&self, cx: &EventContext, blink_interval_ms: u64) {
        delegate::update_caret_blink(
            self.focused,
            &self.blink_last_ms,
            &self.blink_caret_visible,
            cx.frame_time_ms(),
            blink_interval_ms,
        );
    }

    /// SPEC-HAL-101 Stage-4C: Update caret blink from raw frame time.
    fn update_caret_blink_from_frame_time(&self, now_ms: u64, blink_interval_ms: u64) {
        delegate::update_caret_blink(
            self.focused,
            &self.blink_last_ms,
            &self.blink_caret_visible,
            now_ms,
            blink_interval_ms,
        );
    }

    /// Reset caret to visible on user activity.
    /// Called from event handlers (NOT paint phase) - no guard needed.
    pub(crate) fn reset_caret_blink_on_activity(&self, cx: &EventContext) {
        if self.focused {
            delegate::reset_caret_blink(
                &self.blink_last_ms,
                &self.blink_caret_visible,
                cx.frame_time_ms(),
            );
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

    /// SPEC-HAL-319: Mutate placeholder in place (used by ConfigureWidget).
    pub fn set_placeholder(&mut self, placeholder: impl Into<String>) {
        self.config.placeholder = Some(placeholder.into());
    }

    /// SPEC-HAL-319: Read placeholder (used by tree snapshot for diff reporting).
    pub fn placeholder(&self) -> Option<&str> {
        self.config.placeholder.as_deref()
    }

    /// Mark this TextField as embedded inside a host control (e.g. ComboBox).
    /// When embedded, the TextField skips painting its own background and border,
    /// rendering only text, caret, and selection. The host control owns the outer shell.
    pub(crate) fn set_embedded(&mut self, embedded: bool) {
        self.embedded = embedded;
    }

    pub fn text(&self) -> &str {
        self.state.document.text()
    }

    /// Selection state (for embedded hosts that render manually).
    pub(crate) fn selection(&self) -> &Selection {
        &self.state.selection
    }

    /// Cursor position in bytes (for embedded hosts that render manually).
    pub(crate) fn cursor_pos(&self) -> usize {
        self.state.cursor.pos
    }

    /// Clear text content without requiring tree context.
    /// Preserves capture/focus state. For use by embedded hosts (e.g. TagInput).
    pub(crate) fn clear_document(&mut self) {
        self.state.document.set_text("");
        self.state.cursor.pos = 0;
        self.state.selection.anchor = 0;
        self.state.selection.head = 0;
        self.layout_dirty.set(true);
    }

    /// Select all text in the field.
    pub fn select_all(&mut self) {
        let text_len = self.state.document.text().len();
        crate::core::text_edit_delegate::select_all(
            &mut self.state.cursor,
            &mut self.state.selection,
            text_len,
        );
    }

    /// Replace the entire text content programmatically.
    pub fn set_text(&mut self, text: &str) {
        self.state.document.set_text(text);
        self.state.cursor.pos = text.len();
        self.state.selection = Selection::at(text.len());
        self.state.layout_cache.mark_stale();
        self.layout_dirty.set(true);
    }

    // =========================================================================
    // Text editing helpers (Stage 1: minimal changes for compilation)
    // =========================================================================

    /// Reset caret blink to visible
    fn reset_caret_blink(&self, cx: &EventContext) {
        delegate::reset_caret_blink(
            &self.blink_last_ms,
            &self.blink_caret_visible,
            cx.frame_time_ms(),
        );
    }

    // =========================================================================
    // SPEC-HAL-055: Undo/Redo helpers
    // =========================================================================

    /// Capture current state as an EditSnapshot for undo/redo.
    fn capture_snapshot(&self) -> EditSnapshot {
        delegate::capture_snapshot(
            self.state.document.text(),
            &self.state.cursor,
            &self.state.selection,
        )
    }

    /// Record an edit in undo history.
    ///
    /// Call this AFTER the mutation is complete, passing the before snapshot.
    fn record_edit(&mut self, before: EditSnapshot, kind: EditKind, timestamp_ms: u64) {
        delegate::record_edit(
            &mut self.state.undo_history,
            self.state.document.text(),
            &self.state.cursor,
            &self.state.selection,
            before,
            kind,
            timestamp_ms,
        );
    }

    /// Perform undo operation.
    ///
    /// Returns true if undo was performed, false if nothing to undo.
    /// SPEC-HAL-055 Stage 1.1: Clears any active IME composition.
    fn perform_undo(&mut self, cx: &mut EventContext) -> bool {
        let performed = delegate::perform_undo(
            &mut self.state.ime_pre_composition_snapshot,
            &mut self.state.undo_history,
            self.state.document.content_mut(),
            &mut self.state.cursor,
            &mut self.state.selection,
            &self.layout_dirty,
        );
        if performed {
            self.state.document.mark_modified();
            // INV-TEXT-GEOM-PHASE: Mark cache stale after document mutation
            self.layout_dirty.set(true);
            self.state.layout_cache.mark_stale();
            cx.invalidate_layout();
            self.reset_caret_blink(cx);
            self.fire_on_change();
        }
        performed
    }

    /// Perform redo operation.
    ///
    /// Returns true if redo was performed, false if nothing to redo.
    /// SPEC-HAL-055 Stage 1.1: Clears any active IME composition.
    fn perform_redo(&mut self, cx: &mut EventContext) -> bool {
        let performed = delegate::perform_redo(
            &mut self.state.ime_pre_composition_snapshot,
            &mut self.state.undo_history,
            self.state.document.content_mut(),
            &mut self.state.cursor,
            &mut self.state.selection,
            &self.layout_dirty,
        );
        if performed {
            self.state.document.mark_modified();
            // INV-TEXT-GEOM-PHASE: Mark cache stale after document mutation
            self.layout_dirty.set(true);
            self.state.layout_cache.mark_stale();
            cx.invalidate_layout();
            self.reset_caret_blink(cx);
            self.fire_on_change();
        }
        performed
    }

    // =========================================================================
    // Scrolling helpers
    // =========================================================================

    /// SPEC-HAL-107: Single-line TextField uses huge width to prevent wrapping.
    /// Paragraph engine will never wrap at this width, ensuring single visual line.
    /// SPEC-HAL-109 Stage F: Used when editing_policy.single_line is true.
    const SINGLE_LINE_LAYOUT_WIDTH: f32 = 100_000.0;

    /// Get layout width based on editing policy.
    fn layout_width_for_policy(&self, constrained_width: f32) -> f32 {
        if self.editing_policy.single_line {
            Self::SINGLE_LINE_LAYOUT_WIDTH
        } else {
            constrained_width
        }
    }

    /// SPEC-HAL-107: Get caret x_logical from boundaries (no shaping)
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

    /// SPEC-HAL-107: Get total text width from boundaries (sentinel's x_logical)
    fn text_width_from_boundaries(&self) -> f32 {
        let boundaries = self.state.layout_cache.boundaries();
        // Sentinel is the last boundary on line 0 - its x_logical is the line width
        boundaries.last().map(|b| b.x_logical).unwrap_or(0.0)
    }

    /// Compute the x offset from text_viewport.x to the aligned text start.
    /// Returns 0.0 for Left, centering offset for Center, right offset for Right.
    /// When text overflows the viewport, returns 0.0 (scroll takes over).
    fn alignment_offset(&self) -> f32 {
        if self.text_align == TextAlign::Left {
            return 0.0;
        }
        let rect_width = self.cached_paint_rect_width.get();
        if rect_width <= 0.0 {
            return 0.0;
        }
        let viewport_width = (rect_width - self.padding_x * 2.0).max(0.0);
        let text_width = self.text_width_from_boundaries();
        if text_width > viewport_width {
            return 0.0; // overflow — scroll mode, no alignment offset
        }
        match self.text_align {
            TextAlign::Left => 0.0,
            TextAlign::Center => (viewport_width - text_width) / 2.0,
            TextAlign::Right => viewport_width - text_width,
        }
    }

    // =========================================================================
    // Focus target helpers (SPEC-HAL-109 Stage H.1)
    // =========================================================================

    /// Caret X position in content coordinates (INV-H.FOCUS1).
    fn caret_content_x(&self) -> f32 {
        self.caret_x_from_boundaries(self.state.cursor.pos)
    }

    /// Selection head X position in content coordinates (INV-H.FOCUS1).
    fn selection_head_content_x(&self) -> f32 {
        self.caret_x_from_boundaries(self.state.selection.head)
    }

    /// Determine if selection is active (anchor != head).
    fn has_active_selection(&self) -> bool {
        self.state.selection.anchor != self.state.selection.head
    }

    /// Unified focus target X position in content coordinates.
    /// INV-H.FOCUS1: Single source of horizontal focus tracking.
    fn focus_target_content_x(&self) -> f32 {
        if self.has_active_selection() {
            self.selection_head_content_x()
        } else {
            self.caret_content_x()
        }
    }

    // =========================================================================
    // Horizontal scroll visibility (SPEC-HAL-109 Stage H.1)
    // =========================================================================

    /// Ensure focus target is visible within text viewport.
    /// SPEC-HAL-107: Uses boundary lookup instead of prefix-shaping.
    /// SPEC-HAL-109 Stage H.1: Uses unified focus target (INV-H.FOCUS1).
    /// SPEC-HAL-141: Takes &mut self - called from layout/event phase only, not paint.
    fn ensure_focus_visible(&mut self, text_viewport: RectF, caret_margin: f32) {
        let viewport_width = text_viewport.width;

        // Guard: zero-width viewport during intermediate layout passes
        // (e.g. rapid composition while the tree is still being built).
        // Scrolling is meaningless in a zero-width viewport, and the
        // post-condition assertion below cannot hold.
        if viewport_width < 1.0 {
            return;
        }

        let content_width = self.text_width_from_boundaries();
        let scroll_x_before = self.state.scroll_x;

        // INV-H.VIS4: No scroll when content fits viewport
        if content_width <= viewport_width {
            self.state.scroll_x = 0.0;
            return;
        }

        // INV-H.FOCUS1: Single focus target (selection.head or caret)
        let target_x = self.focus_target_content_x();
        let target_w = self.state.layout_cache.caret_thickness();

        // Visibility bounds with margin
        let effective_margin = if viewport_width < caret_margin * 2.0 + target_w + 1.0 {
            0.0
        } else {
            caret_margin
        };
        let visible_left = scroll_x_before + effective_margin;
        let visible_right = scroll_x_before + viewport_width - effective_margin - target_w;

        // INV-H.VIS2: Target fully visible → return (idempotence)
        if target_x >= visible_left && target_x <= visible_right {
            return;
        }

        // Compute new scroll position
        let new_scroll_x = if target_x < visible_left {
            // Target left of viewport → align left edge
            (target_x - effective_margin).max(0.0)
        } else {
            // Target right of viewport → align right edge
            target_x + target_w + effective_margin - viewport_width
        };

        // INV-H.VIS4: Clamp to valid range (no overscroll)
        let max_scroll = (content_width - viewport_width + effective_margin * 2.0).max(0.0);
        let clamped_scroll_x = new_scroll_x.clamp(0.0, max_scroll);

        self.state.scroll_x = clamped_scroll_x;

        // Debug assertions for post-conditions
        #[cfg(debug_assertions)]
        {
            let final_scroll = self.state.scroll_x;
            // INV-H.VIS4: No overscroll
            debug_assert!(
                final_scroll >= 0.0 && final_scroll <= max_scroll + 0.001,
                "INV-H.VIS4 violated: scroll_x {} not in [0, {}]",
                final_scroll,
                max_scroll
            );
            // INV-H.VIS1: Target should be visible.
            // Margin is best-effort: at content boundaries (target_x near 0 or near
            // content_width), scroll can't create margin because it clamps to [0, max_scroll].
            // Only assert the target is actually on-screen.
            let target_viewport_x = target_x - final_scroll;
            debug_assert!(
                target_viewport_x >= -0.5 && target_viewport_x + target_w <= viewport_width + 0.5,
                "INV-H.VIS1 violated: target at {:.1} not visible in viewport width {:.1} \
                 (scroll={:.1}, target_x={:.1})",
                target_viewport_x,
                viewport_width,
                final_scroll,
                target_x
            );
        }
    }

    /// Compute caret X position with scroll offset applied
    /// SPEC-HAL-107: Uses boundary lookup instead of prefix-shaping.
    fn caret_x_scrolled(&self, caret_idx: usize, text_viewport: RectF) -> f32 {
        let text_start_x = text_viewport.x;
        let caret_x_raw = text_start_x + self.caret_x_from_boundaries(caret_idx);
        caret_x_raw - self.state.scroll_x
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

    // =========================================================================
    // INV-TEXT-GEOM-PHASE: Synchronous Cache Rebuild
    // =========================================================================

    /// Synchronously rebuild layout cache.
    ///
    /// INV-TEXT-GEOM-PHASE: Use this when geometry must be read after mutation
    /// in the same handler. Requires text_engine access.
    ///
    /// Pattern:
    /// 1. Perform mutation
    /// 2. mark_stale()
    /// 3. rebuild_layout_cache_now()
    /// 4. Read geometry
    fn rebuild_layout_cache_now(
        &mut self,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        let doc = &self.state.document;
        let doc_version = doc.version();
        let cache = &mut self.state.layout_cache;
        cache.rebuild(doc.text(), doc_version, self.last_layout_width, text_engine);
        self.layout_dirty.set(false);
    }

    /// Public hook for hosts (e.g. ComboBox) that mutate or replace the
    /// embedded TextField during event handling — `set_text()` or rebuilding
    /// the TextField marks the cache stale, but the framework's next layout
    /// pass may not run before paint. Call this from the event handler with
    /// the width paint will use (typically the host's cached content width)
    /// so the next paint reads a fresh cache instead of tripping
    /// `assert_fresh`.
    ///
    /// `font_size` is needed to populate `ascent`/`descent` so paint can
    /// compute the correct text baseline before the next `layout()` pass
    /// runs — without this, a freshly-replaced TextField's metrics are 0
    /// and text renders shifted/clipped.
    pub fn rebuild_layout_cache(
        &mut self,
        layout_width: f32,
        font_size: f32,
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) {
        self.last_layout_width = self.layout_width_for_policy(layout_width);
        let metrics = text_engine.font_metrics(font_size);
        self.ascent = metrics.ascent;
        self.descent = metrics.descent;
        let doc = &self.state.document;
        let doc_version = doc.version();
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.rebuild(doc.text(), doc_version, self.last_layout_width, text_engine);
        self.layout_dirty.set(false);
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
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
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
        if self.start_captured {
            eprintln!(
                "[PE-ACTIVATE-DIAG] #2 TF.layout: start_captured=true entered, text_len={}",
                self.state.document.text().len()
            );
            self.start_captured = false;
            // SPEC-HAL-328 §3.1: request focus + capture via the proper framework
            // machinery. The post-layout handler fires `on_focus` and
            // `on_capture_enter`, which set `self.focused` and
            // `self.blink_caret_visible` for us — no direct state writes here.
            cx.defer_focus_to_self();
            // Place cursor at end of text so user can append.
            self.state.cursor.pos = self.state.document.text().len();
            self.state.cursor.preferred_x = None;
            self.state.selection.clear(self.state.cursor.pos);
            eprintln!(
                "[PE-ACTIVATE-DIAG] #2b TF.layout: defer_focus_to_self called, cursor.pos={}",
                self.state.cursor.pos
            );
        }
        // INV-GEOM-SYNC-TEXTFIELD: Theme geometry sync (CANONICAL LOCATION)
        // Theme → cached field sync MUST happen here in layout(), before paint/event.
        // Paint/event code MUST NOT read theme directly for geometry.
        // Constructor defaults are inert fallbacks only.
        let geom = cx.theme.geometry.text_field;
        let font_size = cx.theme.typography.font_size;
        let line_height = cx.theme.typography.line_height;
        let padding_y = geom.padding_y;
        let padding_x = geom.padding_x;

        // Sync cached geometry for event handler use
        self.padding_x = padding_x;

        let metrics = cx.text_engine.font_metrics(font_size);
        self.ascent = metrics.ascent;
        self.descent = metrics.descent;

        // Text viewport width (inside padding)
        let max_width = constraints.max_width;
        let text_width = (max_width - padding_x * 2.0).max(0.0);

        let doc = &self.state.document;
        let doc_version = doc.version();

        // SPEC-HAL-109 Stage F: Get layout width from policy
        let layout_width = self.layout_width_for_policy(text_width);

        // INV-TEXT-GEOM-PHASE: Track layout width for synchronous rebuild
        self.last_layout_width = layout_width;

        // Configure cache
        let cache = &mut self.state.layout_cache;
        cache.set_font_size(font_size);
        cache.set_color(cx.theme.colors.typography.primary); // use the main text color
        cache.set_caret_thickness(cx.theme.typography.caret_thickness);

        // SPEC-HAL-107: Rebuild if layout_dirty OR cache needs rebuild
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

        let height = padding_y * 2.0 + line_height;
        let width = constraints.max_width;

        // SPEC-HAL-141: Compute scroll visibility in layout phase (not paint).
        // This ensures scroll_x is set before paint reads it.
        let text_viewport = RectF::new(padding_x, padding_y, text_width, line_height);
        let caret_margin = cx.theme.typography.caret_margin;
        self.ensure_focus_visible(text_viewport, caret_margin);

        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.update_caret_blink_from_frame_time(cx.frame_time_ms(), 530);

        self.cached_paint_rect_width.set(rect.width);

        let t = cx.theme;
        let geom = t.geometry.text_field;

        // Paint background + border (skip when embedded in host control like ComboBox)
        if !self.embedded {
            let bg_color = t.colors.surfaces.content;

            // SPEC-HAL-093 v3: per-coordinate snap to physical pixel grid;
            // 1-physical-pixel sunken sculpted border (input control).
            let scale = cx.scale_factor;
            let one_px = cx.one_px();
            let bx = snap_to_physical(rect.x, scale);
            let by = snap_to_physical(rect.y, scale);
            let br = snap_to_physical(rect.x + rect.width, scale);
            let bb = snap_to_physical(rect.y + rect.height, scale);
            let bw = br - bx;
            let bh = bb - by;
            let snapped = RectF::new(bx, by, bw, bh);

            // Background fill (control bg sits at z=2 so it paints above
            // container backgrounds at z=0–1 regardless of paint order).
            cx.scene.push_rect(snapped, bg_color, 2, cx.scene_key);

            // SPEC-HAL-328 §12.3 (amended): Theme::control_border supplies the
            // state-conditioned color and width. The widget paints the SAME 4
            // edge primitives in every state at z-layer 3 — only the colors
            // and edge thickness are modulated. INV-FC-NO-NEW-GEOMETRY: no
            // new primitive is introduced when focus or capture engages.
            //
            // Resting: 4 edges, top+left in `borders.shadow`, bottom+right in
            // `borders.highlight`, thickness 1 physical pixel — sunken
            // sculpted look.
            // Focused (Navigation): 4 edges all in `borders.focus`, thickness
            // `focus_ring.focused_width` (1.0 logical pixel) — uniform colored
            // border.
            // Captured (Capture mode): 4 edges all in `borders.focus`,
            // thickness `focus_ring.captured_width` (2.0 logical pixels) —
            // uniform colored border, thicker.
            let (border_color, border_w_logical) =
                t.control_border(cx.is_focused(), cx.has_capture(), false);
            let edge_thick = if cx.is_focused() {
                // Snap the focus-border width to a whole number of physical
                // pixels so all four edges land on the pixel grid and rasterize
                // crisply and evenly. A raw logical width is fractional in
                // physical pixels at non-integer DPI scales, which smears the
                // vertical edges and makes the sides look uneven (the resting
                // border avoids this by using `one_px`).
                (border_w_logical * scale).round().max(1.0) / scale
            } else {
                one_px
            };
            let top_color = if cx.is_focused() {
                border_color
            } else {
                t.colors.borders.shadow
            };
            let left_color = top_color;
            let bottom_color = if cx.is_focused() {
                border_color
            } else {
                t.colors.borders.highlight
            };
            let right_color = bottom_color;

            // Top edge — full width, top-aligned.
            cx.scene
                .push_rect(RectF::new(bx, by, bw, edge_thick), top_color, 3, None);
            // Left edge — vertically inset to avoid corner overlap.
            cx.scene.push_rect(
                RectF::new(bx, by + edge_thick, edge_thick, bh - 2.0 * edge_thick),
                left_color,
                3,
                None,
            );
            // Bottom edge — full width, bottom-aligned.
            cx.scene.push_rect(
                RectF::new(bx, bb - edge_thick, bw, edge_thick),
                bottom_color,
                3,
                None,
            );
            // Right edge — vertically inset to avoid corner overlap.
            cx.scene.push_rect(
                RectF::new(
                    br - edge_thick,
                    by + edge_thick,
                    edge_thick,
                    bh - 2.0 * edge_thick,
                ),
                right_color,
                3,
                None,
            );
        }

        let padding_x = geom.padding_x;
        let padding_y = geom.padding_y;
        let baseline_offset = t.typography.baseline_offset;
        let font_size = t.typography.font_size;
        let ascent = self.ascent;
        let descent = self.descent;

        let text_viewport = self.text_viewport(rect, padding_x, padding_y);
        // SPEC-HAL-092 Section 8A: Use baseline-anchored text placement
        // INV-TYPO-CTRL-1: Control text uses actual font metrics, not line_height
        // INV-TYPO-CTRL-2: Glyphs must be fully contained within control bounds
        let baseline_y =
            rect.y + compute_control_text_baseline_y(rect.height, ascent, descent, baseline_offset);
        // draw() takes top-of-text-box, so subtract ascent from baseline
        let text_top_y = baseline_y - ascent;

        // Get current caret position (for rendering)
        let caret_idx = self.state.cursor.pos;

        // SPEC-HAL-141: ensure_focus_visible is now called from layout, not paint.
        // Paint only reads scroll_x, never writes it.

        let viewport_width = text_viewport.width;
        let scroll_x = self.state.scroll_x;
        let text_align = self.text_align;
        // Alignment helper: when text fits the viewport, honor text_align;
        // otherwise (overflow), keep the existing left-anchored scroll behavior.
        let align_x_for = |text_width: f32| -> f32 {
            if text_width <= viewport_width {
                match text_align {
                    TextAlign::Left => text_viewport.x,
                    TextAlign::Center => text_viewport.x + (viewport_width - text_width) / 2.0,
                    TextAlign::Right => text_viewport.x + viewport_width - text_width,
                }
            } else {
                text_viewport.x - scroll_x
            }
        };

        // Begin clip
        cx.scene.begin_clip(text_viewport, None);

        // Selection color (semi-transparent like TextArea for consistency)
        let mut sel_color = t.colors.accents.muted;
        sel_color.a = t.typography.selection_alpha;

        let caret_height = ascent + descent;

        // Draw text or placeholder with integrated selection/caret backgrounds
        let text = self.state.document.text();
        if !text.is_empty() {
            if self.layout_dirty.get() {
                // Cache is stale (mutation between layout and paint, or a
                // freshly-constructed TextField whose ascent/descent are
                // still 0). Recompute metrics + text position from the text
                // engine directly. No boundary reads. Selection/caret skip
                // one frame (layout rebuilds cache next frame).
                let metrics = cx.text_engine.font_metrics(font_size);
                let fresh_ascent = metrics.ascent;
                let fresh_descent = metrics.descent;
                let fresh_baseline_y = rect.y
                    + compute_control_text_baseline_y(
                        rect.height,
                        fresh_ascent,
                        fresh_descent,
                        baseline_offset,
                    );
                let fresh_text_top_y = fresh_baseline_y - fresh_ascent;
                let (fresh_text_width, _) = cx.text_engine.measure(text, font_size);
                let fresh_text_x = align_x_for(fresh_text_width);
                let run = cx.text_engine.shape(text, font_size);
                cx.text_engine.draw(
                    &run,
                    fresh_text_x,
                    fresh_text_top_y,
                    t.colors.typography.primary,
                    cx.scene,
                );
            } else {
                // Normal path — cache is fresh, full rendering with
                // selection highlights and caret.
                let text_width = self.text_width_from_boundaries();
                let text_x = align_x_for(text_width);
                let mut backgrounds = Vec::new();

                // Build selection background span if focused and selection active
                if self.focused && self.state.selection.anchor != self.state.selection.head {
                    let sel_start = self.state.selection.anchor.min(self.state.selection.head);
                    let sel_end = self.state.selection.anchor.max(self.state.selection.head);

                    let x0_logical = self.x_for_selection_start(sel_start);
                    let x1_logical = self.x_for_selection_end(sel_end);
                    let sel_width = x1_logical - x0_logical;

                    if sel_width > 0.01 {
                        backgrounds.push(TextBackgroundSpan {
                            x_offset: x0_logical,
                            y_offset: 0.0,
                            width: sel_width,
                            height: caret_height,
                            color: sel_color,
                        });
                    }
                }

                // Build caret background span if captured and visible
                if cx.has_capture() && self.blink_caret_visible.get() {
                    let caret_x_logical = self.caret_x_from_boundaries(caret_idx);
                    backgrounds.push(TextBackgroundSpan {
                        x_offset: caret_x_logical,
                        y_offset: 0.0,
                        width: t.typography.caret_thickness,
                        height: caret_height,
                        color: t.colors.accents.primary,
                    });
                }

                // Draw text with integrated backgrounds (selection renders before glyphs, caret after)
                let run = cx.text_engine.shape(text, font_size);
                cx.text_engine.draw_with_backgrounds(
                    &run,
                    text_x,
                    text_top_y,
                    t.colors.typography.primary,
                    backgrounds,
                    cx.scene,
                );
            }
        } else if let Some(ref placeholder) = self.config.placeholder {
            if !placeholder.is_empty() {
                let (ph_width, _) = cx.text_engine.measure(placeholder, font_size);
                let placeholder_x = align_x_for(ph_width);
                let run = cx.text_engine.shape(placeholder, font_size);
                let mut color = t.colors.typography.muted;
                color.a = t.typography.placeholder_opacity;
                cx.text_engine
                    .draw(&run, placeholder_x, text_top_y, color, cx.scene);
            }

            // Draw caret via text pipeline for cross-pipeline z-order
            if cx.has_capture() && self.blink_caret_visible.get() {
                let caret_x = align_x_for(0.0);
                let caret_bg = vec![TextBackgroundSpan {
                    x_offset: 0.0,
                    y_offset: 0.0,
                    width: t.typography.caret_thickness,
                    height: caret_height,
                    color: t.colors.accents.primary,
                }];
                let empty_run = cx.text_engine.shape("\u{200B}", font_size);
                cx.text_engine.draw_with_backgrounds(
                    &empty_run,
                    caret_x,
                    text_top_y,
                    t.colors.typography.primary,
                    caret_bg,
                    cx.scene,
                );
            }
        } else {
            // No text and no placeholder - just draw caret if captured
            if cx.has_capture() && self.blink_caret_visible.get() {
                let caret_x = align_x_for(0.0);
                let caret_bg = vec![TextBackgroundSpan {
                    x_offset: 0.0,
                    y_offset: 0.0,
                    width: t.typography.caret_thickness,
                    height: caret_height,
                    color: t.colors.accents.primary,
                }];
                let empty_run = cx.text_engine.shape("\u{200B}", font_size);
                cx.text_engine.draw_with_backgrounds(
                    &empty_run,
                    caret_x,
                    text_top_y,
                    t.colors.typography.primary,
                    caret_bg,
                    cx.scene,
                );
            }
        }

        // End clip
        cx.scene.end_clip();
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        // Reset caret to visible on any user activity (event phase, not paint phase)
        self.reset_caret_blink_on_activity(cx);

        // SPEC-HAL-108 §13: Centralized policy enforcement (focused Key/Text only)
        if cx.keyboard_mode == KeyboardAuthorityMode::Capture
            && matches!(event, Event::Key(_) | Event::Text(_))
        {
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
                // Use cached padding_x (synced from theme in layout)
                let padding_x = self.padding_x;

                match pe.kind {
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        cx.request_keyboard_capture();
                        self.focused = true;

                        // Request pointer capture for drag
                        cx.capture_pointer(PointerButton::Primary);

                        // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                        if self.layout_dirty.get() {
                            self.rebuild_layout_cache_now(cx.text_engine());
                        }

                        // Immediate caret placement via hit-test
                        let boundaries = self.state.layout_cache.boundaries();
                        let scroll_x = self.state.scroll_x;
                        let align_offset = self.alignment_offset();
                        let x_logical = pe.local_pos.0 - padding_x - align_offset + scroll_x;
                        let hit_pos = hit_test_x_y(boundaries, x_logical, 0.0);

                        // SPEC-HAL-107 §6.7: Selection reset rules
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
                            // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                            if self.layout_dirty.get() {
                                self.rebuild_layout_cache_now(cx.text_engine());
                            }
                            let boundaries = self.state.layout_cache.boundaries();
                            let scroll_x = self.state.scroll_x;
                            let align_offset = self.alignment_offset();
                            let x_logical = pe.local_pos.0 - padding_x - align_offset + scroll_x;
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
                        // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                        if self.layout_dirty.get() {
                            self.rebuild_layout_cache_now(cx.text_engine());
                        }
                        // Double-click: select word at click position
                        let boundaries = self.state.layout_cache.boundaries();
                        let text = self.state.document.text();
                        let scroll_x = self.state.scroll_x;
                        let align_offset = self.alignment_offset();
                        let x_logical = pe.local_pos.0 - padding_x - align_offset + scroll_x;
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
            // SPEC-HAL-107: Key handling via substrate (no char-based helpers)
            Event::Key(KeyEvent {
                key_code,
                modifiers,
                is_down: true,
                ..
            }) if cx.keyboard_mode == KeyboardAuthorityMode::Capture => {
                // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                if self.layout_dirty.get() {
                    self.rebuild_layout_cache_now(cx.text_engine());
                }
                let boundaries = self.state.layout_cache.boundaries();
                let mut cursor_moved = false;

                match key_code {
                    KeyCode::Enter => {
                        // Mark commit-in-progress BEFORE on_submit so the
                        // ensuing release_keyboard_capture's on_capture_leave
                        // sees the flag and skips firing on_cancel (would be
                        // a double-dispatch — see on_capture_leave below).
                        self.commit_pending = true;
                        if let Some(cb) = &mut self.on_submit {
                            cb(self.state.document.text());
                            cx.invalidate_layout();
                        }
                        if let Some(target) = self.on_submit_redirect {
                            cx.redirect_focus(target);
                        }
                        // SPEC-HAL-328 §11.4: single-line TextField Enter
                        // commits and releases capture.
                        cx.release_keyboard_capture();
                        return true;
                    }
                    KeyCode::Escape => {
                        if let Some(cb) = &mut self.on_cancel {
                            cb();
                            cx.invalidate_layout();
                        }
                        return true;
                    }
                    KeyCode::Left => {
                        let text = self.state.document.text();
                        delegate::handle_left_key(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                            text,
                            modifiers,
                        );
                        cursor_moved = true;
                    }
                    KeyCode::Right => {
                        let text = self.state.document.text();
                        delegate::handle_right_key(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                            text,
                            modifiers,
                        );
                        cursor_moved = true;
                    }
                    KeyCode::Home => {
                        delegate::handle_home_key(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                            modifiers.shift,
                        );
                        cursor_moved = true;
                    }
                    KeyCode::End => {
                        delegate::handle_end_key(
                            &mut self.state.cursor,
                            &mut self.state.selection,
                            boundaries,
                            modifiers.shift,
                        );
                        cursor_moved = true;
                    }
                    KeyCode::Backspace => {
                        let edit_kind = delegate::edit_kind_for_backspace(&self.state.selection);
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        if modifiers.alt || modifiers.ctrl {
                            crate::core::editing::apply_delete_word_back(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                            );
                        } else {
                            delegate::perform_backspace(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                            );
                        }
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        self.state.layout_cache.mark_stale();
                        self.rebuild_layout_cache_now(cx.text_engine());
                        cx.invalidate_layout();
                        self.fire_on_change();
                        cursor_moved = true;
                    }
                    KeyCode::Delete => {
                        let edit_kind = delegate::edit_kind_for_delete(&self.state.selection);
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        if modifiers.alt || modifiers.ctrl {
                            crate::core::editing::apply_delete_word_forward(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                            );
                        } else {
                            delegate::perform_delete(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                            );
                        }
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        self.state.layout_cache.mark_stale();
                        self.rebuild_layout_cache_now(cx.text_engine());
                        cx.invalidate_layout();
                        self.fire_on_change();
                        cursor_moved = true;
                    }
                    // Space is treated as text input (prevents activation fallback)
                    KeyCode::Space => {
                        let edit_kind = delegate::edit_kind_for_insert(&self.state.selection);
                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        delegate::perform_text_insert(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            " ",
                        );
                        self.record_edit(before, edit_kind, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        self.state.layout_cache.mark_stale();
                        self.rebuild_layout_cache_now(cx.text_engine());
                        cx.invalidate_layout();
                        self.fire_on_change();
                        return true;
                    }
                    _ => {}
                }

                if cursor_moved {
                    self.reset_caret_blink(cx);
                }
                cursor_moved
            }
            // SPEC-HAL-107: Text input via substrate
            Event::Text(text_event) if cx.keyboard_mode == KeyboardAuthorityMode::Capture => {
                // Clipboard and selection shortcuts: Cmd (macOS) or Ctrl (Windows/Linux)
                #[cfg(target_os = "macos")]
                let shortcut_mod = text_event.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = text_event.modifiers.ctrl;

                // Select All: Cmd/Ctrl + A
                if shortcut_mod && (text_event.text == "a" || text_event.text == "A") {
                    delegate::select_all(
                        &mut self.state.cursor,
                        &mut self.state.selection,
                        self.state.document.len(),
                    );
                    self.reset_caret_blink(cx);
                    return true;
                }

                // SPEC-HAL-055: Undo - Cmd/Ctrl + Z (without Shift)
                if shortcut_mod
                    && !text_event.modifiers.shift
                    && (text_event.text == "z" || text_event.text == "Z")
                {
                    self.perform_undo(cx);
                    return true;
                }

                // SPEC-HAL-055: Redo - Shift+Cmd+Z (macOS) or Ctrl+Y / Ctrl+Shift+Z (Windows/Linux)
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

                // SPEC-HAL-056: Copy - Cmd/Ctrl + C
                if shortcut_mod && (text_event.text == "c" || text_event.text == "C") {
                    if let Some(selected_text) = delegate::get_selection_text(
                        self.state.document.text(),
                        &self.state.selection,
                    ) {
                        cx.clipboard_set_text(selected_text);
                    }
                    return true;
                }

                // SPEC-HAL-056: Cut - Cmd/Ctrl + X
                if shortcut_mod && (text_event.text == "x" || text_event.text == "X") {
                    // Copy selected text to clipboard first
                    if let Some(selected_text) = delegate::get_selection_text(
                        self.state.document.text(),
                        &self.state.selection,
                    ) {
                        cx.clipboard_set_text(selected_text);

                        let before = self.capture_snapshot();
                        let timestamp = cx.frame_time_ms();
                        // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                        if self.layout_dirty.get() {
                            self.rebuild_layout_cache_now(cx.text_engine());
                        }
                        let boundaries = self.state.layout_cache.boundaries();
                        delegate::perform_cut(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                        );
                        self.record_edit(before, EditKind::Cut, timestamp);
                        self.state.document.mark_modified();
                        self.layout_dirty.set(true);
                        self.state.layout_cache.mark_stale();
                        self.rebuild_layout_cache_now(cx.text_engine());
                        cx.invalidate_layout();
                        self.reset_caret_blink(cx);
                        self.fire_on_change();
                    }
                    return true;
                }

                // SPEC-HAL-056: Paste - Cmd/Ctrl + V
                if shortcut_mod && (text_event.text == "v" || text_event.text == "V") {
                    if let Some(clipboard_text) = cx.clipboard_get_text() {
                        // SPEC-HAL-109 Stage F: Policy-controlled newline normalization
                        let paste_text = if self.editing_policy.normalize_paste_newlines {
                            delegate::normalize_paste_newlines(clipboard_text)
                        } else {
                            clipboard_text
                        };

                        if !paste_text.is_empty() {
                            let before = self.capture_snapshot();
                            let timestamp = cx.frame_time_ms();
                            // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                            if self.layout_dirty.get() {
                                self.rebuild_layout_cache_now(cx.text_engine());
                            }
                            let boundaries = self.state.layout_cache.boundaries();
                            delegate::perform_paste(
                                self.state.document.content_mut(),
                                &mut self.state.selection,
                                &mut self.state.cursor,
                                boundaries,
                                &paste_text,
                            );
                            self.record_edit(before, EditKind::Paste, timestamp);
                            self.state.document.mark_modified();
                            self.reset_caret_blink(cx);
                            self.layout_dirty.set(true);
                            self.state.layout_cache.mark_stale();
                            self.rebuild_layout_cache_now(cx.text_engine());
                            cx.invalidate_layout();
                            self.fire_on_change();
                        }
                    }
                    return true;
                }

                // Skip text insertion for other modifier combos
                if text_event.modifiers.ctrl || text_event.modifiers.meta {
                    return false;
                }

                // Apply input filter — reject characters that don't pass.
                if let Some(ref filter) = self.input_filter {
                    if !text_event.text.chars().all(|c| filter(c)) {
                        return true; // Consume event but don't insert
                    }
                }

                let edit_kind = delegate::edit_kind_for_insert(&self.state.selection);
                let before = self.capture_snapshot();
                let timestamp = cx.frame_time_ms();
                // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                if self.layout_dirty.get() {
                    self.rebuild_layout_cache_now(cx.text_engine());
                }
                let boundaries = self.state.layout_cache.boundaries();
                delegate::perform_text_insert(
                    self.state.document.content_mut(),
                    &mut self.state.selection,
                    &mut self.state.cursor,
                    boundaries,
                    &text_event.text,
                );
                self.record_edit(before, edit_kind, timestamp);
                self.state.document.mark_modified();
                self.reset_caret_blink(cx);
                self.layout_dirty.set(true);
                self.state.layout_cache.mark_stale();
                self.rebuild_layout_cache_now(cx.text_engine());
                self.fire_on_change();
                cx.invalidate_layout();
                true
            }
            // SPEC-HAL-055 Stage 1.1: IME composition events
            Event::Ime(ime_event) if cx.keyboard_mode == KeyboardAuthorityMode::Capture => {
                match ime_event {
                    ImeEvent::PreEdit { text, cursor: _ } => {
                        delegate::handle_ime_preedit(
                            &mut self.state.ime_pre_composition_snapshot,
                            &mut self.state.undo_history,
                            self.state.document.text(),
                            &self.state.cursor,
                            &self.state.selection,
                        );
                        let _ = text; // Acknowledge pre-edit text
                        self.reset_caret_blink(cx);
                        true
                    }
                    ImeEvent::Commit { text } => {
                        self.state.undo_history.resume();
                        let before = self
                            .state
                            .ime_pre_composition_snapshot
                            .take()
                            .unwrap_or_else(|| {
                                delegate::capture_snapshot(
                                    self.state.document.text(),
                                    &self.state.cursor,
                                    &self.state.selection,
                                )
                            });
                        // INV-TEXT-GEOM-PHASE: Rebuild cache before geometry read
                        if self.layout_dirty.get() {
                            self.rebuild_layout_cache_now(cx.text_engine());
                        }
                        let boundaries = self.state.layout_cache.boundaries();
                        delegate::perform_ime_commit_insert(
                            self.state.document.content_mut(),
                            &mut self.state.selection,
                            &mut self.state.cursor,
                            boundaries,
                            text,
                        );
                        let timestamp = cx.frame_time_ms();
                        self.record_edit(before, EditKind::ImeCommit, timestamp);
                        self.state.document.mark_modified();
                        self.reset_caret_blink(cx);
                        self.layout_dirty.set(true);
                        self.state.layout_cache.mark_stale();
                        cx.invalidate_layout();
                        true
                    }
                    ImeEvent::Cancel => {
                        delegate::handle_ime_cancel(
                            &mut self.state.ime_pre_composition_snapshot,
                            &mut self.state.undo_history,
                        );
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
        self.blink_caret_visible.set(true);
        self.blink_last_ms.set(cx.frame_time_ms());
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_blur");
        self.focused = false;
        self.blink_caret_visible.set(false);
        // Clear drag mode on blur
        self.state.drag_mode = TextFieldDragMode::None;
        // SPEC-HAL-055 Stage 1.1: Clear IME composition on blur
        self.state.clear_composition();
        self.state.undo_history.resume();
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_enter");
        self.hover = true;
        self.reset_caret_blink_on_activity(cx);
    }

    fn on_hover_leave(&mut self, _cx: &mut EventContext) {
        tracing::info!("TextField: on_hover_leave");
        self.hover = false;
    }

    fn capture_eligible(&self) -> bool {
        self.config.is_enabled && !self.config.is_read_only
    }

    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        eprintln!(
            "[PE-ACTIVATE-DIAG] #5 TF.on_capture_enter: fired, select_all_on_capture={}, text_len={}, cursor.pos={}",
            self.select_all_on_capture,
            self.state.document.text().len(),
            self.state.cursor.pos
        );
        if self.select_all_on_capture {
            self.select_all();
        }
        self.focused = true;
        self.reset_caret_blink_on_activity(_cx);
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        // SPEC-HAL-328 §3.2: capture release is the framework's domain.
        // This is the notification — the widget reacts to capture loss
        // without consulting Escape itself (framework already intercepted).
        //
        // Edit-lifecycle signal: if a commit just fired (Enter path), the
        // commit_pending flag is set; skip on_cancel to avoid double
        // dispatch with the on_submit that already ran. All other
        // capture-release paths (framework Escape, focus-elsewhere,
        // programmatic) reach here with commit_pending=false and DO fire
        // on_cancel. Consumers (PE editor_registry — SPEC-HAL-260A §6.3)
        // route this to EditIntent::Cancel which clears edit_session.
        //
        // Same shape as ComboBox::on_capture_leave → close_without_commit
        // → on_cancelled guard against committed_latch.
        if !self.commit_pending {
            if let Some(cb) = &mut self.on_cancel {
                cb();
            }
        }
        self.commit_pending = false;
        // SPEC-HAL-026: invalidate layout so the host's reconciliation
        // pass runs on the next frame. PE Body's edit_session unmount
        // (body.rs step 6a) is the canonical consumer — without this
        // dirty mark, the editor child stays in the tree (and visually
        // mounted in edit mode) until an unrelated event triggers
        // layout. The framework's request_continuous_frames_after_mode_
        // transition (app.rs:2566) schedules paint, not layout.
        //
        // Unconditional: on_capture_leave is only invoked on a real
        // capture release. Standalone TextField hosts pay one no-op
        // layout pass per release, which is acceptable.
        cx.invalidate_layout();
        // Keep focused — capture release doesn't blur.
    }

    fn debug_type_name(&self) -> &'static str {
        "TextField"
    }
}

// ============================================================================
// Test Harness (SPEC-HAL-109 Stage J: Consolidated)
// ============================================================================

#[cfg(any(test, feature = "test-harness"))]
use crate::widgets::text_widget_test_harness::{TextWidgetTestHarness, TextWidgetTestHarnessRead};

#[cfg(any(test, feature = "test-harness"))]
impl TextWidgetTestHarness for TextField {
    fn focused_mut(&mut self) -> &mut bool {
        &mut self.focused
    }

    fn cursor_mut(&mut self) -> &mut TextCursor {
        &mut self.state.cursor
    }

    fn selection_mut(&mut self) -> &mut Selection {
        &mut self.state.selection
    }

    fn layout_cache_mut(&mut self) -> &mut TextLayoutCache {
        &mut self.state.layout_cache
    }
}

#[cfg(any(test, feature = "test-harness"))]
impl TextWidgetTestHarnessRead for TextField {
    fn cursor_ref(&self) -> &TextCursor {
        &self.state.cursor
    }

    fn selection_ref(&self) -> &Selection {
        &self.state.selection
    }
}

/// TextField-specific test helpers (not shared with TextArea).
#[cfg(any(test, feature = "test-harness"))]
impl TextField {
    /// Replace config for testing policy behavior.
    pub fn set_config_for_test(&mut self, config: TextFieldConfig) {
        self.config = config;
    }

    /// Get current scroll_x for test assertions.
    pub fn scroll_x_for_test(&self) -> f32 {
        self.state.scroll_x
    }

    /// Set scroll_x directly for testing.
    pub fn set_scroll_x_for_test(&mut self, scroll_x: f32) {
        self.state.scroll_x = scroll_x;
    }

    /// Set cursor position for testing (also clears selection).
    pub fn set_cursor_pos_for_test(&mut self, pos: usize) {
        self.state.cursor.pos = pos;
        self.state.selection.anchor = pos;
        self.state.selection.head = pos;
    }

    /// Create text viewport for testing with given width.
    pub fn text_viewport_for_test(&self, viewport_width: f32) -> RectF {
        // Match layout padding (8.0, 4.0)
        RectF::new(8.0, 4.0, viewport_width, 20.0)
    }

    /// Call ensure_focus_visible with test viewport.
    /// SPEC-HAL-141: Now requires &mut self since ensure_focus_visible mutates scroll_x.
    pub fn ensure_visible_for_test(&mut self, viewport_width: f32) {
        let viewport = self.text_viewport_for_test(viewport_width);
        // Use default caret_margin (4.0) for tests
        self.ensure_focus_visible(viewport, 4.0);
    }
}
