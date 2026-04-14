// RFC-HAL-305: Console Widget — High-Throughput Colored Log Display
//
// Architecture: Console (container) → ScrollArea → ConsoleBody
// Shared state via Rc<RefCell<ConsoleState>>.
// Same pattern as OrderBook (RFC-HAL-303).
//
// Storage: SlidingWindow<ConsoleLine> — Halcyon's ring buffer
// (crate::core::sliding_window). Auto-evicts oldest on push.
// FORBID-305-5: Do NOT use VecDeque.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, KeyCode};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, PaintSink, RoundedCorners, LAYER_CONTENT, LAYER_OVERLAY};
use crate::core::sliding_window::SlidingWindow;
use crate::core::widget::{
    EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast,
};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::utils::id::TreeWidgetId;
use crate::engines::virtualization::VirtualizationEngine;
use crate::model::tabular::row_heights::RowHeights;
use crate::utils::id::WidgetInternalId;
use crate::widgets::scroll_area::ScrollArea;
use crossbeam_channel::Receiver;

// ─── Text Model (RFC-HAL-305 §3) ────────────────────────

/// Visual style for a console span.
/// RFC-HAL-305 §3: Resolved at paint time (INV-305-4).
#[derive(Clone, Debug, Default)]
pub struct ConsoleStyle {
    /// Foreground color. None = level default or theme primary.
    pub fg: Option<Color>,
    /// Background color. None = transparent.
    pub bg: Option<Color>,
    /// Bold — renders as lightened color (20%).
    /// Real bold font variant requires font switching (future).
    pub bold: bool,
    /// Italic — no-op until font variant switching is available.
    /// Field exists for API stability (RFC-HAL-305 §3).
    pub italic: bool,
    /// Dimmed — alpha multiplied by 0.5.
    pub dim: bool,
    /// Underline — 1px line below text.
    pub underline: bool,
}

/// A single styled text span within a console line.
#[derive(Clone, Debug)]
pub struct ConsoleSpan {
    /// Text content.
    pub text: String,
    /// Visual style.
    pub style: ConsoleStyle,
}

/// A single line of console output.
#[derive(Clone, Debug)]
pub struct ConsoleLine {
    /// Styled text spans.
    pub spans: Vec<ConsoleSpan>,
    /// Optional log level (determines default color when span.fg is None).
    pub level: Option<ConsoleLevel>,
}

impl Default for ConsoleLine {
    fn default() -> Self {
        Self {
            spans: Vec::new(),
            level: None,
        }
    }
}

/// Log severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl ConsoleLevel {
    /// Short tag string for display.
    pub fn tag(self) -> &'static str {
        match self {
            ConsoleLevel::Trace => "TRACE",
            ConsoleLevel::Debug => "DEBUG",
            ConsoleLevel::Info => "INFO",
            ConsoleLevel::Warn => "WARN",
            ConsoleLevel::Error => "ERROR",
        }
    }
}

// NOTE: Level-default colors are resolved at paint time inside
// ConsoleBody::paint using theme colors for Trace/Debug/Info and
// hardcoded colors for Warn/Error. There is NO default_color()
// method — the widget must have theme access to resolve correctly
// (dark mode, custom themes). FORBID-305-4.

// ─── Console Config ──────────────────────────────────────

/// How long entries handle overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleOverflowMode {
    /// Horizontal scroll for long entries. Fixed row height.
    HorizontalScroll,
    /// Wrap entries at viewport edge. Variable row height.
    /// Requires Phase 6 variable-height virtualization.
    Wrap,
}

impl Default for ConsoleOverflowMode {
    fn default() -> Self {
        ConsoleOverflowMode::HorizontalScroll
    }
}

/// RFC-HAL-305 §12: Interaction policy governing Console behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsolePolicy {
    /// Scroll only. No text selection, no search.
    OutputOnly,
    /// OutputOnly + text selection via click+drag. Ctrl+C copies selection.
    Selectable,
    /// Selectable + Ctrl+F search bar. Level/source filter.
    Interactive,
}

impl Default for ConsolePolicy {
    fn default() -> Self {
        ConsolePolicy::OutputOnly
    }
}

/// RFC-HAL-305 §11.5: Console viewing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleViewMode {
    /// Auto-follow tail. Live data from SlidingWindow.
    Live,
    /// Frozen snapshot. User scrolls freely within cloned history.
    Review,
}

pub struct ConsoleConfig {
    /// RFC-HAL-305 §12: Interaction policy. Default: OutputOnly.
    pub policy: ConsolePolicy,
    /// Maximum lines in ring buffer. Default: 10_000.
    /// INV-305-0: Bounded memory (enforced by SlidingWindow).
    pub capacity: usize,
    /// Row height in logical pixels. Default: 16.0.
    pub row_height: f32,
    /// Font size. Default: 12.0.
    pub font_size: f32,
    /// Left padding. Default: 8.0.
    pub padding_left: f32,
    /// If true, widget signals needs_animation().
    pub live: bool,
    /// How long entries handle viewport overflow.
    /// Default: HorizontalScroll.
    pub overflow: ConsoleOverflowMode,
}

impl Default for ConsoleConfig {
    fn default() -> Self {
        Self {
            policy: ConsolePolicy::default(),
            capacity: 10_000,
            row_height: 16.0,
            font_size: 12.0,
            padding_left: 8.0,
            live: true,
            overflow: ConsoleOverflowMode::default(),
        }
    }
}

// ─── Console State (shared between Console + ConsoleBody) ─

pub(crate) struct ConsoleState {
    /// INV-305-0: Ring buffer. SlidingWindow auto-evicts oldest.
    pub lines: SlidingWindow<ConsoleLine>,
    pub config: ConsoleConfig,
    /// Scroll Y offset from ScrollArea (set by Console in layout).
    pub scroll_y: f32,
    /// Viewport height (set by Console in layout).
    pub viewport_h: f32,
    /// Visible range engine. Uses RowHeights for O(1) fixed / O(log N) variable.
    pub virtualization: VirtualizationEngine,
    /// Height oracle. Fixed-height mode for Phase 1.
    pub row_heights: RowHeights,
    /// Identity sorted indices — [0, 1, 2, ..., len-1].
    /// Resized on line count change. No sorting.
    pub sorted_indices: Vec<usize>,
    /// Topology stamp — incremented on push/clear.
    pub topology_stamp: u64,
    /// Cached visible range (first, last_exclusive, y_offset).
    pub visible_range: (usize, usize, f32),
    /// Maximum content width across all measured entries (for horizontal scroll).
    pub max_content_width: f32,
    /// RFC-HAL-305 §11.5: Current viewing mode.
    pub view_mode: ConsoleViewMode,
    /// RFC-HAL-305 §11.5: Frozen snapshot of entire window (Review mode only).
    pub snapshot: Option<Vec<ConsoleLine>>,
    /// Monotonic push counter. Incremented on every push.
    pub push_count: u64,
    /// Push count at the moment the snapshot was taken.
    pub snapshot_push_count: u64,
}

impl ConsoleState {
    fn new(config: ConsoleConfig) -> Self {
        let capacity = config.capacity;
        let row_height = config.row_height;
        Self {
            lines: SlidingWindow::new(capacity),
            config,
            scroll_y: 0.0,
            viewport_h: 0.0,
            virtualization: VirtualizationEngine::new(),
            row_heights: RowHeights::with_fixed_height(row_height),
            sorted_indices: Vec::new(),
            topology_stamp: 0,
            visible_range: (0, 0, 0.0),
            max_content_width: 0.0,
            view_mode: ConsoleViewMode::Live,
            snapshot: None,
            push_count: 0,
            snapshot_push_count: 0,
        }
    }

    /// Line count for the active view (snapshot in Review, live in Live).
    pub fn effective_line_count(&self) -> usize {
        match &self.snapshot {
            Some(snap) => snap.len(),
            None => self.lines.len(),
        }
    }

    /// Sync sorted_indices to match current line count, then compute visible range.
    pub fn compute_visible_range(&mut self) {
        let line_count = self.effective_line_count();

        // Resize identity indices if line count changed.
        if self.sorted_indices.len() != line_count {
            self.sorted_indices.clear();
            self.sorted_indices.extend(0..line_count);
            self.topology_stamp += 1;
        }

        let viewport_bottom = self.scroll_y + self.viewport_h;
        self.visible_range = self.virtualization.compute_visible_range(
            self.scroll_y,
            viewport_bottom,
            &self.row_heights,
            &self.sorted_indices,
            self.topology_stamp,
        );
    }
}

// ─── Console Update (channel-based) ──────────────────────

pub enum ConsoleUpdate {
    Line(ConsoleLine),
    Clear,
}

// ─── Console Widget (container) ──────────────────────────

pub struct Console {
    id: WidgetInternalId,
    pub(crate) state: Rc<RefCell<ConsoleState>>,
    /// ScrollArea child NodeId (for programmatic scroll).
    scroll_area_id: Option<NodeId>,
    /// Pending scroll-to-bottom request (applied in layout).
    pending_scroll_to_bottom: bool,
    /// INV-305-7: manual_scroll lives on Console container, not shared state.
    manual_scroll: bool,
    /// Channel receiver for cross-thread updates.
    update_rx: Option<Receiver<ConsoleUpdate>>,
    /// Track line count to detect new content in layout.
    last_line_count: usize,
    /// True when update() drained content this frame. Cleared next frame.
    has_pending_activity: bool,
    /// Value last passed to scroll_to_y in step 3.
    /// Used to detect external (user) scroll: if ScrollArea target
    /// differs from this value, the user scrolled.
    last_set_target: f32,
    /// Cached pill rect for hit-testing (set in paint_overlay, read in handle_event).
    /// In LOCAL coordinates (relative to Console's origin).
    review_pill_rect: Cell<Option<RectF>>,
    /// Review indicator: current opacity (0.0 = hidden, 1.0 = visible).
    indicator_alpha: f32,
    /// Review indicator: countdown timer before fade starts (seconds).
    indicator_timer: f32,
    /// Review indicator: mouse is hovering directly over the indicator.
    indicator_hovered: bool,
    /// One-shot: reset horizontal scroll on next step 3 execution.
    pending_horizontal_reset: bool,
}

impl Console {
    pub fn new() -> Self {
        Self::with_config(ConsoleConfig::default())
    }

    pub fn with_config(config: ConsoleConfig) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: Rc::new(RefCell::new(ConsoleState::new(config))),
            scroll_area_id: None,
            pending_scroll_to_bottom: true,
            manual_scroll: false,
            update_rx: None,
            last_line_count: 0,
            has_pending_activity: true,
            last_set_target: 0.0,
            review_pill_rect: Cell::new(None),
            indicator_alpha: 0.0,
            indicator_timer: 0.0,
            indicator_hovered: false,
            pending_horizontal_reset: false,
        }
    }

    pub fn with_capacity(mut self, capacity: usize) -> Self {
        {
            let mut state = self.state.borrow_mut();
            state.lines = SlidingWindow::new(capacity);
        }
        self
    }

    /// Create the inner body widget (shares state via Rc).
    pub fn create_body(&self) -> ConsoleBody {
        ConsoleBody::new(Rc::clone(&self.state))
    }

    /// Create a channel for cross-thread updates.
    /// Returns (self, sender).
    pub fn with_update_channel(
        mut self,
    ) -> (Self, crossbeam_channel::Sender<ConsoleUpdate>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.update_rx = Some(rx);
        (self, tx)
    }

    /// Set the ScrollArea NodeId (for auto-scroll-to-bottom).
    pub fn set_scroll_area(&mut self, id: NodeId) {
        self.scroll_area_id = Some(id);
    }

    /// Push a line directly (same-thread).
    /// SlidingWindow auto-evicts oldest when at capacity.
    pub fn push_line(&self, line: ConsoleLine) {
        let mut state = self.state.borrow_mut();
        state.lines.push(line);
        state.push_count += 1;
    }

    /// Convenience: push a plain text line with optional level.
    pub fn push_text(&self, text: &str, level: Option<ConsoleLevel>) {
        self.push_line(ConsoleLine {
            spans: vec![ConsoleSpan {
                text: text.to_string(),
                style: ConsoleStyle::default(),
            }],
            level,
        });
    }

    /// Clear all lines by replacing with a fresh SlidingWindow.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        let capacity = state.config.capacity;
        state.lines = SlidingWindow::new(capacity);
    }
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Console {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;

        // Store viewport height for ConsoleBody's visible range computation.
        // ConsoleBody receives unbounded max_height from ScrollArea — that is
        // the content constraint, NOT the viewport. The viewport is Console's
        // own height.
        {
            let mut state = self.state.borrow_mut();
            state.viewport_h = h;
        }

        // Pre-step: force subtree re-layout when pending scroll.
        // After return from Review, ConsoleBody's content_extent is stale
        // (snapshot size). ConsoleBody must re-layout to report live content_h
        // so ScrollArea computes correct max_scroll for step 3's scroll_to.
        if self.pending_scroll_to_bottom {
            if let Some(sa_id) = self.scroll_area_id {
                _cx.tree.mark_layout_dirty(sa_id);
                for child_id in _cx.tree.children(sa_id) {
                    _cx.tree.mark_layout_dirty(child_id);
                }
            }
        }

        // Layout ScrollArea child.
        if !children.is_empty() {
            let body_constraints = Constraints::new(w, w, h, h);
            _cx.layout_child(children[0], body_constraints);
            _cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        // ── Auto-scroll logic ──────────────────────────────
        //
        // CRITICAL ORDER:
        // 1. Detect manual scroll FIRST (read target BEFORE we touch anything)
        // 2. Detect new content → set pending only if !manual_scroll
        // 3. Execute pending scroll
        //
        // If step 1 ran AFTER step 3, auto-scroll would override the user's
        // drag position before detection. That's the scrollbar drag bug.

        // Step 1: Detect manual scroll.
        // SKIP when pending_scroll_to_bottom is set — the scroll position is stale
        // and about to be reset by step 3. Detecting manual scroll on stale state
        // would immediately re-lock after return-to-Live.
        if !self.pending_scroll_to_bottom {
            if let Some(sa_id) = self.scroll_area_id {
                if let Some(node) = _cx.tree.node(sa_id) {
                    if let Some(sa) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                        let target_y = sa.target_scroll_y();
                        let state = self.state.borrow();
                        let content_h = state.lines.len() as f32 * state.config.row_height;
                        let max_scroll = (content_h - h).max(0.0);
                        let at_bottom = max_scroll < 1.0
                            || (max_scroll - target_y) < state.config.row_height * 1.5;
                        let user_scrolled = (target_y - self.last_set_target).abs() > 0.5;

                        if user_scrolled && !at_bottom {
                            self.manual_scroll = true;
                        } else if at_bottom && self.manual_scroll {
                            self.manual_scroll = false;
                        }
                    }
                }
            }
        }

        // Step 1b: Enter Review mode when manual scroll detected.
        // INV-305-10: Full-window clone — data source's concern.
        // INV-305-11: Clone does not block live window.
        if self.manual_scroll {
            let view_mode = self.state.borrow().view_mode;
            if view_mode == ConsoleViewMode::Live {
                let mut state = self.state.borrow_mut();
                let entries: Vec<ConsoleLine> = state.lines.iter().cloned().collect();
                let count = entries.len();
                state.snapshot_push_count = state.push_count;
                state.snapshot = Some(entries);
                state.view_mode = ConsoleViewMode::Review;
                // Reset virtualization indices for snapshot dimensions.
                state.sorted_indices.clear();
                state.sorted_indices.extend(0..count);
                state.topology_stamp += 1;
            }
        }

        // Step 2: Detect new content.
        {
            let state = self.state.borrow();
            let line_count = state.lines.len();
            if line_count != self.last_line_count {
                self.last_line_count = line_count;
                if !self.manual_scroll {
                    self.pending_scroll_to_bottom = true;
                    // Force ScrollArea + ConsoleBody to re-layout so
                    // content_extent/max_scroll reflect new line count.
                    // Without this, layout skip logic returns stale
                    // content_h → scroll_to_y clamps to old max.
                    if let Some(sa_id) = self.scroll_area_id {
                        _cx.tree.mark_layout_dirty(sa_id);
                        for child_id in _cx.tree.children(sa_id) {
                            _cx.tree.mark_layout_dirty(child_id);
                        }
                    }
                }
            }
        }

        // Step 3: Execute pending scroll-to-bottom (one-shot — INV-305-12).
        if self.pending_scroll_to_bottom {
            self.pending_scroll_to_bottom = false;
            if let Some(sa_id) = self.scroll_area_id {
                if let Some(node) = _cx.tree.node_mut(sa_id) {
                    if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                        let state = self.state.borrow();
                        let content_h = state.lines.len() as f32 * state.config.row_height;
                        let target = (content_h - h).max(0.0);
                        if self.pending_horizontal_reset {
                            // One-shot: instant jump + X reset on return from Review.
                            self.pending_horizontal_reset = false;
                            sa.scroll_to(0.0, target);
                        } else {
                            // Ongoing auto-follow: smooth Y only.
                            // Lerp hides the 1-frame lag between content growth
                            // and scroll correction. No thumb bounce.
                            sa.scroll_to_y(target);
                        }
                        self.last_set_target = target;
                    }
                }
            }
        }

        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(
            rect,
            cx.theme.colors.surfaces.content,
            LAYER_CONTENT,
            None,
        );
    }

    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {
        self.has_pending_activity = false;

        // Drain update channel.
        let updates: Vec<ConsoleUpdate> = self
            .update_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();

        if !updates.is_empty() {
            self.has_pending_activity = true;
        }

        let mut new_lines = false;
        for update in updates {
            match update {
                ConsoleUpdate::Line(line) => {
                    self.push_line(line);
                    new_lines = true;
                }
                ConsoleUpdate::Clear => {
                    self.clear();
                }
            }
        }

        if new_lines && !self.manual_scroll {
            self.pending_scroll_to_bottom = true;
        }

        // Review indicator fade logic.
        const INDICATOR_SHOW_DELAY: f32 = 2.0;
        const INDICATOR_FADE_DURATION: f32 = 0.3;

        if self.state.borrow().view_mode == ConsoleViewMode::Review {
            if self.indicator_hovered {
                // Mouse over indicator — stay fully visible.
                self.indicator_alpha = 1.0;
                self.indicator_timer = INDICATOR_SHOW_DELAY;
            } else if self.indicator_timer > 0.0 {
                // Timer counting down — stay visible.
                self.indicator_timer -= _dt;
                self.indicator_alpha = 1.0;
            } else if self.indicator_alpha > 0.0 {
                // Fading out.
                self.indicator_alpha = (self.indicator_alpha - _dt / INDICATOR_FADE_DURATION).max(0.0);
            }
        } else {
            self.indicator_alpha = 0.0;
            self.indicator_timer = 0.0;
        }
    }

    fn needs_animation(&self) -> bool {
        self.state.borrow().config.live
            || self.has_pending_activity
            || self.pending_scroll_to_bottom
            || self.indicator_alpha > 0.001
            || self.indicator_timer > 0.0
            || self.update_rx.as_ref().map_or(false, |rx| !rx.is_empty())
    }

    fn handle_event(
        &mut self,
        _cx: &mut EventContext,
        event: &Event,
        phase: EventPhase,
    ) -> bool {
        match event {
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble)
                && pe.kind == crate::core::event::PointerEventKind::Down =>
            {
                if self.state.borrow().view_mode == ConsoleViewMode::Review {
                    if let Some(indicator_rect) = self.review_pill_rect.get() {
                        let (lx, ly) = pe.local_pos;
                        if lx >= indicator_rect.x && lx <= indicator_rect.x + indicator_rect.width
                            && ly >= indicator_rect.y && ly <= indicator_rect.y + indicator_rect.height
                        {
                            self.manual_scroll = false;
                            self.pending_scroll_to_bottom = true;
                            {
                                let mut state = self.state.borrow_mut();
                                state.snapshot = None;
                                state.view_mode = ConsoleViewMode::Live;
                                state.topology_stamp += 1;
                                state.max_content_width = 0.0;
                            }
                            self.indicator_alpha = 0.0;
                            self.indicator_timer = 0.0;
                            self.indicator_hovered = false;
                            self.pending_horizontal_reset = true;
                            return true;
                        }
                    }
                }
                false
            }
            Event::Pointer(pe) if phase == EventPhase::Bubble
                && pe.kind == crate::core::event::PointerEventKind::Move =>
            {
                if self.state.borrow().view_mode == ConsoleViewMode::Review {
                    // Any mouse movement resets the visibility timer.
                    self.indicator_timer = 2.0;
                    self.indicator_alpha = 1.0;

                    // Check hover state.
                    if let Some(indicator_rect) = self.review_pill_rect.get() {
                        let (lx, ly) = pe.local_pos;
                        self.indicator_hovered = lx >= indicator_rect.x
                            && lx <= indicator_rect.x + indicator_rect.width
                            && ly >= indicator_rect.y
                            && ly <= indicator_rect.y + indicator_rect.height;
                    }
                }
                false // Don't consume — let move bubble normally.
            }
            Event::Key(ke) if phase == EventPhase::Target
                && ke.is_down && !ke.is_repeat =>
            {
                match ke.key_code {
                    KeyCode::Space | KeyCode::End => {
                        self.manual_scroll = false;
                        self.pending_scroll_to_bottom = true;
                        {
                            let mut state = self.state.borrow_mut();
                            state.snapshot = None;
                            state.view_mode = ConsoleViewMode::Live;
                            state.topology_stamp += 1;
                            state.max_content_width = 0.0;
                        }
                        self.indicator_alpha = 0.0;
                        self.indicator_timer = 0.0;
                        self.indicator_hovered = false;
                        self.pending_horizontal_reset = true;
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let state = self.state.borrow();
        if state.view_mode != ConsoleViewMode::Review || self.indicator_alpha < 0.01 {
            self.review_pill_rect.set(None);
            return;
        }

        let alpha = self.indicator_alpha;
        let new_count = state.push_count.saturating_sub(state.snapshot_push_count);

        let count_label = if new_count == 1 {
            format!("\u{2193}  {} new entry", new_count)
        } else {
            format!("\u{2193}  {} new entries", new_count)
        };

        let font_size = 13.0;
        let count_run = cx.text_engine.shape(&count_label, font_size);
        let font_metrics = cx.text_engine.font_metrics(font_size);

        let pad_h = 20.0;
        let pad_v = 8.0;
        let indicator_w = count_run.width + pad_h * 2.0;
        let indicator_h = font_size + pad_v * 2.0;

        // Centered horizontally, 16px above bottom edge (clear of scrollbar).
        let indicator_x = rect.x + (rect.width - indicator_w) / 2.0;
        let indicator_y = rect.y + rect.height - indicator_h - 16.0;

        // Background: solid dark, high opacity.
        let bg = Color::from_hex(0x1E1E2E).with_alpha(0.94 * alpha);
        cx.scene.push_rounded_rect(
            RectF::new(indicator_x, indicator_y, indicator_w, indicator_h),
            bg,
            RoundedCorners::uniform(indicator_h / 2.0),
            LAYER_OVERLAY,
            cx.scene_key,
        );

        // 1px accent border at top for visual anchor.
        let accent = cx.theme.colors.accents.primary;
        cx.scene.push_rect(
            RectF::new(indicator_x + 4.0, indicator_y, indicator_w - 8.0, 1.0),
            accent.with_alpha(0.7 * alpha),
            LAYER_OVERLAY,
            cx.scene_key,
        );

        // Text: WHITE for readability on dark background.
        // Draw text at LAYER_OVERLAY — text_engine.draw() hardcodes z_index=0
        // (LAYER_CONTENT) which renders BEHIND the LAYER_OVERLAY background.
        let text_y = indicator_y + (indicator_h - (font_metrics.ascent + font_metrics.descent.abs())) / 2.0;
        let text_color = Color::from_hex(0xE0E0E0).with_alpha(alpha);
        PaintSink::push_text_with_backgrounds(
            cx.scene,
            &count_run,
            indicator_x + pad_h,
            text_y,
            text_color,
            Vec::new(),
            LAYER_OVERLAY,
            cx.scene_key,
        );

        // Cache LOCAL rect for hit-test + hover.
        let local_rect = RectF::new(
            indicator_x - rect.x,
            indicator_y - rect.y,
            indicator_w,
            indicator_h,
        );
        self.review_pill_rect.set(Some(local_rect));

        // Overlay hit region for click priority over scrollbar.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(indicator_x, indicator_y, indicator_w, indicator_h),
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });
    }

    fn debug_type_name(&self) -> &'static str {
        "Console"
    }
}

impl WidgetDowncast for Console {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// ─── Console Body (inner paint widget) ───────────────────

pub struct ConsoleBody {
    id: WidgetInternalId,
    pub(crate) state: Rc<RefCell<ConsoleState>>,
}

impl ConsoleBody {
    pub(crate) fn new(state: Rc<RefCell<ConsoleState>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state,
        }
    }
}

impl Widget for ConsoleBody {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let mut state = self.state.borrow_mut();
        let content_h = state.effective_line_count() as f32 * state.config.row_height;
        let viewport_width = constraints.max_width;

        // viewport_h is written by Console::layout (container).
        // Do NOT use constraints.max_height — ScrollArea passes unbounded.
        state.compute_visible_range();

        // For HorizontalScroll mode, report full content width.
        // For Wrap mode, content width = viewport width (wrapping handled in paint).
        let content_w = match state.config.overflow {
            ConsoleOverflowMode::HorizontalScroll => {
                // Use cached max_content_width if available, otherwise viewport.
                state.max_content_width.max(viewport_width)
            }
            ConsoleOverflowMode::Wrap => viewport_width,
        };

        LayoutResult::new(
            Size::new(viewport_width, content_h),
            Size::new(content_w, content_h),
        )
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let mut tracked_max_w: f32 = 0.0;

        // Scope the immutable borrow.
        {
            let state = self.state.borrow();
            let row_h = state.config.row_height;
            let font_size = state.config.font_size;
            let pad_left = state.config.padding_left;

            if state.effective_line_count() == 0 {
                return;
            }

            let font_metrics = cx.text_engine.font_metrics(font_size);
            let text_y_offset =
                (row_h - (font_metrics.ascent + font_metrics.descent.abs())) / 2.0;

            // INV-305-5: Paint only visible entries.
            let (first, last, _y_offset) = state.visible_range;
            let line_count = state.effective_line_count();
            let first = first.min(line_count);
            let last = last.min(line_count);

            for i in first..last {
                // Read from snapshot in Review mode, live window in Live mode.
                let line = match &state.snapshot {
                    Some(snap) => snap.get(i),
                    None => state.lines.get(i),
                };
                if let Some(line) = line {
                    // Absolute content-space Y for line i.
                    let y = rect.y + i as f32 * row_h;

                    let level_color = match line.level {
                        Some(ConsoleLevel::Trace) => cx.theme.colors.typography.muted,
                        Some(ConsoleLevel::Debug) => cx.theme.colors.typography.secondary,
                        Some(ConsoleLevel::Info) => cx.theme.colors.typography.primary,
                        Some(ConsoleLevel::Warn) => Color::from_hex(0xF39C12),
                        Some(ConsoleLevel::Error) => Color::from_hex(0xE74C3C),
                        None => cx.theme.colors.typography.primary,
                    };

                    let mut x = rect.x + pad_left;

                    for span in &line.spans {
                        // Resolve foreground color.
                        let mut color = span.style.fg.unwrap_or(level_color);

                        // RFC-HAL-305 §9.1: Bold = lighten color 20%.
                        if span.style.bold {
                            color = color.lighten(0.2);
                        }

                        // RFC-HAL-305 §9.1: Dim = alpha × 0.5.
                        if span.style.dim {
                            color = color.with_alpha(color.a * 0.5);
                        }

                        let run = cx.text_engine.shape(&span.text, font_size);
                        let span_width = run.width;

                        // Background rect (behind text).
                        if let Some(bg) = span.style.bg {
                            cx.scene.push_rect(
                                RectF::new(x, y, span_width, row_h),
                                bg,
                                LAYER_CONTENT,
                                None,
                            );
                        }

                        // Draw text.
                        cx.text_engine.draw(
                            &run,
                            x,
                            y + text_y_offset,
                            color,
                            cx.scene,
                        );

                        // Underline (1px line below text baseline).
                        if span.style.underline {
                            let underline_y = y + text_y_offset + font_metrics.ascent + 1.0;
                            cx.scene.push_rect(
                                RectF::new(x, underline_y, span_width, 1.0),
                                color,
                                LAYER_CONTENT,
                                None,
                            );
                        }

                        x += span_width;
                    }

                    // Track max content width for horizontal scroll extent.
                    let entry_width = x - rect.x;
                    if entry_width > tracked_max_w {
                        tracked_max_w = entry_width;
                    }
                }
            }
        }

        // Update max content width for layout's content_size.
        {
            let mut state = self.state.borrow_mut();
            if tracked_max_w > state.max_content_width {
                state.max_content_width = tracked_max_w;
            }
        }
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut state = self.state.borrow_mut();
        if (state.scroll_y - scroll_y).abs() < 0.001 {
            return false;
        }
        state.scroll_y = scroll_y;
        state.compute_visible_range();
        true
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "ConsoleBody"
    }
}

impl WidgetDowncast for ConsoleBody {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
