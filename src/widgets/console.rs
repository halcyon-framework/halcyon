//! Styled console entries, explicit updates and retained text review.
//!
//! [`Console`] and [`ConsoleBody`] share entry storage and view geometry. The
//! framework's typed composition mounts the container, [`ScrollArea`] and body;
//! direct mutations remain separate from widget-tree invalidation. An optional
//! unbounded update channel is applied during the container's ordinary Update.
//!
//! [`ConsoleLine`] contains owned spans; [`parse_ansi`] is a separate, stateless
//! utility rather than part of [`Console::push_text`]. Selection uses entry indices
//! and byte offsets, with an independent full snapshot while reviewing history.
//! The current text/wrap caches follow SPEC-HAL-344's Console-side ownership;
//! SPEC-HAL-305 supplies the Console design context.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, LAYER_CONTENT, LAYER_OVERLAY, TextBackgroundSpan, ZIndex},
        sliding_window::SlidingWindow,
        text_engine::UiText,
        text_selection::{find_word_boundaries, hit_test_run, x_for_offset},
        widget::{EventContext, LayoutContext, PaintContext, ScrollSyncInvalidation, UpdateContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, OverlayHitRegion},
    },
    engines::virtualization::VirtualizationEngine,
    model::tabular::row_heights::RowHeights,
    platform::font_manager::DesktopFont,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::scroll_area::ScrollArea,
};
use crossbeam_channel::Receiver;

const CONSOLE_TEXT_LAYER: ZIndex = LAYER_CONTENT + 1;

// Owned entry text and stored style are separate from paint-time resolution.

/// Stored styling for one [`ConsoleSpan`], resolved by the body painter.
///
/// The default has no foreground/background overrides and all flags false.
/// Foreground falls back to the entry level or theme. Bold lightens the color by
/// 0.2 and dim halves its alpha; neither selects a font variant. Italic and
/// underline are retained data flags without current drawing. Span backgrounds
/// are drawn in HorizontalScroll mode, but not in Wrap mode.
#[derive(Clone, Debug, Default)]
pub struct ConsoleStyle {
    /// Foreground override; `None` uses the entry level's paint-time color or theme primary.
    pub fg: Option<Color>,

    /// Background override; `None` adds no span background.
    /// Currently drawn only in [`ConsoleOverflowMode::HorizontalScroll`].
    pub bg: Option<Color>,

    /// Lightens the resolved foreground by 0.2; does not change font weight.
    pub bold: bool,

    /// Stored italic flag, including ANSI input; currently does not change drawing.
    pub italic: bool,

    /// Multiplies the resolved foreground alpha by 0.5.
    pub dim: bool,

    /// Stored underline flag, including ANSI input; currently does not draw an underline.
    pub underline: bool,
}

/// Owned text and its stored [`ConsoleStyle`] within a console entry.
#[derive(Clone, Debug)]
pub struct ConsoleSpan {
    /// Owned UTF-8 content passed to the existing text/wrapping pipeline.
    pub text: String,

    /// Stored style resolved when this span is painted.
    pub style: ConsoleStyle,
}

/// One owned console entry containing ordered styled spans and an optional level.
///
/// A logical entry can occupy multiple visual rows in Wrap mode. The default has
/// an empty span vector and no severity level.
#[derive(Clone, Debug)]
pub struct ConsoleLine {
    /// Ordered owned spans whose text forms this entry's selection/copy content.
    pub spans: Vec<ConsoleSpan>,

    /// Optional severity used for default foreground when a span's `fg` is `None`.
    pub level: Option<ConsoleLevel>,
}

impl Default for ConsoleLine {
    /// Creates an empty entry with no spans and no severity level.
    fn default() -> Self {
        Self {
            spans: Vec::new(),
            level: None,
        }
    }
}

/// Severity metadata used for paint-time foreground fallback and uppercase tags.
///
/// Trace, Debug and Info use the current theme's muted, secondary and primary
/// text colors. Warn and Error use the painter's fixed amber and red colors.
/// A span foreground override takes precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleLevel {
    /// Trace-level entry; uses muted theme text unless a span overrides it.
    Trace,

    /// Debug-level entry; uses secondary theme text unless a span overrides it.
    Debug,

    /// Information-level entry; uses primary theme text unless a span overrides it.
    Info,

    /// Warning entry; uses the painter's fixed amber foreground fallback.
    Warn,

    /// Error entry; uses the painter's fixed red foreground fallback.
    Error,
}

impl ConsoleLevel {
    /// Returns exactly `TRACE`, `DEBUG`, `INFO`, `WARN` or `ERROR` for this level.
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

/// Parses the current ASCII CSI/SGR subset into nonempty owned [`ConsoleSpan`]s.
///
/// Style starts at [`ConsoleStyle::default`] on each call and never carries across
/// calls. Plain UTF-8 text is copied by scalar. SGR supports reset, bold, dim,
/// italic and underline; codes 22, 23 and 24 clear their respective flags, while
/// 39 and 49 clear foreground/background overrides. It handles fixed 16-color
/// values, indexed 256-color values and RGB components clamped to 255. The indexed
/// cube uses uniform 51-unit steps, followed by grayscale; out-of-range palette
/// indices become white.
///
/// Unsupported parameters are ignored. A scanned non-SGR CSI terminator is
/// consumed without applying style. This is not a terminal emulator or streaming
/// decoder, and [`Console::push_text`] does not invoke it automatically.
///
/// # Panics
///
/// CSI parameters and terminators must be ASCII. A non-ASCII character in that
/// scan is advanced one byte and can leave the cursor inside a UTF-8 scalar,
/// causing a subsequent string slice to panic.
pub fn parse_ansi(input: &str) -> Vec<ConsoleSpan> {
    let mut spans = Vec::new();
    let mut current_style = ConsoleStyle::default();
    let mut current_text = String::new();
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        if bytes[i] == 0x1b && i + 1 < len && bytes[i + 1] == b'[' {
            if !current_text.is_empty() {
                spans.push(ConsoleSpan {
                    text:  std::mem::take(&mut current_text),
                    style: current_style.clone(),
                });
            }

            i += 2;
            let mut params = Vec::new();
            let mut param_buf = String::new();

            while i < len {
                let c = bytes[i] as char;
                if c.is_ascii_digit() {
                    param_buf.push(c);
                    i += 1;
                } else if c == ';' {
                    params.push(param_buf.parse::<u32>().unwrap_or(0));
                    param_buf.clear();
                    i += 1;
                } else {
                    // Finish the parameter preceding this terminator.
                    if !param_buf.is_empty() {
                        params.push(param_buf.parse::<u32>().unwrap_or(0));
                    }

                    // Only an SGR terminator applies the completed parameters.
                    if c == 'm' {
                        apply_sgr_params(&params, &mut current_style);
                    }
                    i += 1;
                    break;
                }
            }
        } else {
            // Regular character — consume full UTF-8 codepoint.
            let rest = &input[i..];
            let ch = rest.chars().next().unwrap();
            current_text.push(ch);
            i += ch.len_utf8();
        }
    }

    if !current_text.is_empty() {
        spans.push(ConsoleSpan {
            text:  current_text,
            style: current_style,
        });
    }

    spans.retain(|s| !s.text.is_empty());

    spans
}

const ANSI_COLORS: [u32; 8] = [0x000000, 0xCC0000, 0x00CC00, 0xCCCC00, 0x3333CC, 0xCC00CC, 0x00CCCC, 0xCCCCCC];

const ANSI_BRIGHT_COLORS: [u32; 8] = [0x555555, 0xFF5555, 0x55FF55, 0xFFFF55, 0x5555FF, 0xFF55FF, 0x55FFFF, 0xFFFFFF];

fn apply_sgr_params(params: &[u32], style: &mut ConsoleStyle) {
    if params.is_empty() {
        *style = ConsoleStyle::default();
        return;
    }

    let mut i = 0;
    while i < params.len() {
        match params[i] {
            0 => *style = ConsoleStyle::default(),
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            4 => style.underline = true,
            22 => {
                style.bold = false;
                style.dim = false;
            }
            23 => style.italic = false,
            24 => style.underline = false,
            n @ 30..=37 => {
                style.fg = Some(Color::from_hex(ANSI_COLORS[(n - 30) as usize]));
            }
            39 => style.fg = None,
            n @ 40..=47 => {
                style.bg = Some(Color::from_hex(ANSI_COLORS[(n - 40) as usize]));
            }
            49 => style.bg = None,
            n @ 90..=97 => {
                style.fg = Some(Color::from_hex(ANSI_BRIGHT_COLORS[(n - 90) as usize]));
            }
            n @ 100..=107 => {
                style.bg = Some(Color::from_hex(ANSI_BRIGHT_COLORS[(n - 100) as usize]));
            }
            38 => {
                if i + 1 < params.len() {
                    match params[i + 1] {
                        5 if i + 2 < params.len() => {
                            style.fg = Some(ansi_256_to_color(params[i + 2]));
                            i += 2;
                        }
                        2 if i + 4 < params.len() => {
                            let r = params[i + 2].min(255) as f32 / 255.0;
                            let g = params[i + 3].min(255) as f32 / 255.0;
                            let b = params[i + 4].min(255) as f32 / 255.0;
                            style.fg = Some(Color::from_srgb(r, g, b, 1.0));
                            i += 4;
                        }
                        _ => {
                            i += 1;
                        }
                    }
                }
            }
            48 => {
                if i + 1 < params.len() {
                    match params[i + 1] {
                        5 if i + 2 < params.len() => {
                            style.bg = Some(ansi_256_to_color(params[i + 2]));
                            i += 2;
                        }
                        2 if i + 4 < params.len() => {
                            let r = params[i + 2].min(255) as f32 / 255.0;
                            let g = params[i + 3].min(255) as f32 / 255.0;
                            let b = params[i + 4].min(255) as f32 / 255.0;
                            style.bg = Some(Color::from_srgb(r, g, b, 1.0));
                            i += 4;
                        }
                        _ => {
                            i += 1;
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn ansi_256_to_color(n: u32) -> Color {
    match n {
        0..=7 => Color::from_hex(ANSI_COLORS[n as usize]),
        8..=15 => Color::from_hex(ANSI_BRIGHT_COLORS[(n - 8) as usize]),
        16..=231 => {
            let n = n - 16;
            let r = ((n / 36) * 51) as f32 / 255.0;
            let g = (((n % 36) / 6) * 51) as f32 / 255.0;
            let b = ((n % 6) * 51) as f32 / 255.0;
            Color::from_srgb(r, g, b, 1.0)
        }
        232..=255 => {
            let v = (8 + (n - 232) * 10).min(255) as f32 / 255.0;
            Color::from_srgb(v, v, v, 1.0)
        }
        _ => Color::WHITE,
    }
}

// Level fallback stays in Paint, where the current theme is available.

// Raw configuration and the existing input/view data values.

/// How the body lays out entries wider than its viewport.
///
/// HorizontalScroll is the default fixed-height path. Wrap computes visual lines
/// and replaces estimated entry heights with measurements from visible Paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleOverflowMode {
    /// Keeps one fixed-height row per entry and exposes measured horizontal extent.
    HorizontalScroll,

    /// Wraps text at the available width with variable entry heights.
    Wrap,
}

impl Default for ConsoleOverflowMode {
    /// Selects [`Self::HorizontalScroll`].
    fn default() -> Self {
        ConsoleOverflowMode::HorizontalScroll
    }
}

/// Selects the current Console input branch, not a separate data model.
///
/// OutputOnly still permits ordinary scrolling and return-to-Live controls.
/// Selectable and Interactive currently share text selection/copy behavior;
/// Interactive does not add a search bar or filtering UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsolePolicy {
    /// Allows output viewing, scrolling and resume controls without text selection.
    OutputOnly,

    /// Enables pointer text selection and the platform Copy/SelectAll text shortcuts.
    Selectable,

    /// Uses the same selection/copy branch as Selectable; adds no current search/filter UI.
    Interactive,
}

impl Default for ConsolePolicy {
    /// Selects [`Self::OutputOnly`].
    fn default() -> Self {
        ConsolePolicy::OutputOnly
    }
}

/// Data value describing the live entry window or a frozen review snapshot.
///
/// This enum does not provide a public mounted-mode setter. The container's
/// existing scroll, selection and resume paths control actual transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleViewMode {
    /// Reads the live SlidingWindow and participates in the existing tail-follow path.
    Live,

    /// Reads an independent full-window clone while the live buffer continues receiving entries.
    Review,
}

/// Raw position ordered first by entry index, then by byte offset.
///
/// The offset is within concatenated span text for the active view. Construction
/// and comparison do not validate an entry, byte boundary or grapheme boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleTextPosition {
    /// Entry index in the active live window or review snapshot.
    pub entry_index: usize,

    /// Byte offset within that entry's concatenated span text; not validated here.
    pub byte_offset: usize,
}

impl PartialOrd for ConsoleTextPosition {
    /// Returns `Some` of the same total entry-then-byte comparison as [`Self::cmp`].
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ConsoleTextPosition {
    /// Compares entry indices first, then byte offsets when entry indices match.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.entry_index.cmp(&other.entry_index).then(self.byte_offset.cmp(&other.byte_offset))
    }
}

/// Raw anchor/head endpoints for cross-entry console text selection.
///
/// Endpoints may be reversed. Helpers compare/copy them without validating their
/// entries or UTF-8/grapheme boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleTextSelection {
    /// Stored selection origin, retained when a Shift-click extends the head.
    pub anchor: ConsoleTextPosition,

    /// Stored moving or final endpoint; may precede the anchor.
    pub head: ConsoleTextPosition,
}

impl ConsoleTextSelection {
    /// Copies endpoints into ascending entry-then-byte order without validating them.
    pub fn ordered(&self) -> (ConsoleTextPosition, ConsoleTextPosition) {
        if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) }
    }

    /// Reports whether the two stored endpoints compare equal; does not inspect text.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

/// Raw storage, text geometry and input configuration for [`Console`].
///
/// Values are stored without validation or normalization. Defaults are OutputOnly,
/// 10,000 live entries, 16-unit rows, 12-unit font size, 8-unit left padding,
/// `live = true` and HorizontalScroll. Capacity bounds live entry count, not text
/// bytes, review snapshots, caches or queued channel payloads.
///
/// A zero capacity is accepted at construction; a later push into that buffer
/// panics in the underlying storage.
pub struct ConsoleConfig {
    /// Input policy; defaults to [`ConsolePolicy::OutputOnly`].
    pub policy: ConsolePolicy,

    /// Maximum live ring entry count, default 10,000.
    /// Does not bound entry text, the review snapshot, caches or the update channel.
    /// Zero is accepted here but a later push into zero-capacity storage panics.
    pub capacity: usize,

    /// Raw logical row height, default 16.0; also the estimate/base row height for wrapping.
    pub row_height: f32,

    /// Raw text size, default 12.0; not checked for finiteness or positivity.
    pub font_size: f32,

    /// Raw logical left inset for entry text, default 8.0.
    pub padding_left: f32,

    /// Continuous animation demand term, default `true`.
    /// Setting it false does not remove other pending/channel/review/selection demand.
    pub live: bool,

    /// Text overflow mode; defaults to [`ConsoleOverflowMode::HorizontalScroll`].
    pub overflow: ConsoleOverflowMode,
}

impl Default for ConsoleConfig {
    /// Creates the documented raw OutputOnly/10,000-entry geometry and live defaults.
    fn default() -> Self {
        Self {
            policy:       ConsolePolicy::default(),
            capacity:     10_000,
            row_height:   16.0,
            font_size:    12.0,
            padding_left: 8.0,
            live:         true,
            overflow:     ConsoleOverflowMode::default(),
        }
    }
}

// Shared retained entry storage, active view and derived viewport geometry.

pub(crate) struct ConsoleState {
    // Live entry count is ring-bounded; config values remain raw.
    pub lines:  SlidingWindow<ConsoleLine>,
    pub config: ConsoleConfig,
    text_font:  UiText,

    // The container stores viewport geometry; ScrollArea supplies settled vertical offset.
    pub scroll_y:   f32,
    pub viewport_h: f32,
    pub viewport_w: f32,

    // The oracle supports fixed rows or estimated/measured wrapped entry heights.
    pub virtualization: VirtualizationEngine,
    pub row_heights:    RowHeights,

    // Identity indices and their stamp qualify the cached visible range.
    pub sorted_indices: Vec<usize>,
    pub topology_stamp: u64,
    pub visible_range:  (usize, usize, f32),

    // Horizontal extent grows from measured entries until an existing reset.
    pub max_content_width: f32,

    // Review retains an independent clone; live pushes keep their own count.
    pub view_mode:  ConsoleViewMode,
    pub snapshot:   Option<Vec<ConsoleLine>>,
    pub push_count: u64,

    // Track which view/push generation the retained height oracle represents.
    row_heights_push_count:         u64,
    row_heights_view_mode:          ConsoleViewMode,
    wrap_height_correction_pending: bool,

    // Snapshot push generation and raw active-view selection endpoints.
    pub snapshot_push_count: u64,
    pub text_selection:      Option<ConsoleTextSelection>,

    // Settled horizontal offset used by entry hit testing.
    pub scroll_x: f32,
}

impl ConsoleState {
    fn new(config: ConsoleConfig) -> Self {
        let capacity = config.capacity;
        let row_height = config.row_height;

        Self {
            lines: SlidingWindow::new(capacity),
            text_font: UiText::new(config.font_size, None),
            config,
            scroll_y: 0.0,
            viewport_h: 0.0,
            viewport_w: 0.0,
            virtualization: VirtualizationEngine::new(),
            row_heights: RowHeights::with_fixed_height(row_height),
            sorted_indices: Vec::new(),
            topology_stamp: 0,
            visible_range: (0, 0, 0.0),
            max_content_width: 0.0,
            view_mode: ConsoleViewMode::Live,
            snapshot: None,
            push_count: 0,
            row_heights_push_count: 0,
            row_heights_view_mode: ConsoleViewMode::Live,
            wrap_height_correction_pending: false,
            snapshot_push_count: 0,
            text_selection: None,
            scroll_x: 0.0,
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
        self.visible_range =
            self.virtualization
                .compute_visible_range(self.scroll_y, viewport_bottom, &self.row_heights, &self.sorted_indices, self.topology_stamp);
    }

    fn reset_wrap_row_heights(&mut self) {
        let line_count = self.effective_line_count();
        let estimate = self.config.row_height;
        self.row_heights = RowHeights::with_variable_heights();
        for _ in 0..line_count {
            self.row_heights.push_with_height(estimate);
        }

        self.row_heights_push_count = self.push_count;
        self.row_heights_view_mode = self.view_mode;
        self.topology_stamp += 1;
    }

    fn sync_wrap_row_heights(&mut self, width_changed: bool) -> bool {
        if width_changed || self.row_heights.fixed_height().is_some() || self.row_heights_view_mode != self.view_mode {
            self.reset_wrap_row_heights();
            return true;
        }

        let line_count = self.effective_line_count();
        let estimate = self.config.row_height;

        if self.view_mode == ConsoleViewMode::Review {
            let changed = self.row_heights.len() != line_count;
            if changed {
                self.reset_wrap_row_heights();
            } else {
                self.row_heights_push_count = self.push_count;
            }
            return changed;
        }

        // Reconstruct counts before height mutation: convert the push delta,
        // then guard the existing-plus-new sum before deriving evictions.
        let Ok(new_entries) = usize::try_from(self.push_count.saturating_sub(self.row_heights_push_count)) else {
            self.reset_wrap_row_heights();
            return true;
        };

        let old_len = self.row_heights.len();
        let Some(pre_eviction_len) = old_len.checked_add(new_entries) else {
            self.reset_wrap_row_heights();
            return true;
        };

        let evicted = pre_eviction_len.saturating_sub(line_count);

        // Inconsistent eviction arithmetic falls back to fresh estimates.
        if evicted > old_len || pre_eviction_len.saturating_sub(evicted) != line_count {
            self.reset_wrap_row_heights();
            return true;
        }

        for _ in 0..evicted {
            self.row_heights.remove(0);
        }

        // Estimate heights for newly pushed entries after removing evicted heights.
        for _ in 0..new_entries {
            self.row_heights.push_with_height(estimate);
        }

        self.row_heights_push_count = self.push_count;

        evicted > 0 || new_entries > 0
    }

    fn total_content_height(&self) -> f32 {
        (0..self.effective_line_count()).map(|index| self.row_heights.height_at(index)).sum()
    }
}

// Explicit channel input is applied by the container's ordinary Update.

/// Owned message applied by the container's ordinary Update channel drain.
///
/// Messages are collected from the unbounded channel, then applied in receive
/// order. They do not carry a widget-tree scheduling or delivery guarantee.
pub enum ConsoleUpdate {
    /// Appends the owned [`ConsoleLine`] to the live ring and increments the push count.
    Line(ConsoleLine),

    /// Replaces only live entry storage, retaining the current review snapshot and counters.
    Clear,
}

// Container state coordinates the framework-composed ScrollArea/body subtree.

/// Retained container coordinating console storage, scrolling and text review.
///
/// Shares internal entry/view state with its [`ConsoleBody`]. The framework's
/// typed composition mounts and wires Console → [`ScrollArea`] → body in one tree;
/// [`create_body`](Self::create_body) alone does not mount anything. Review holds an
/// independent full snapshot while the live ring receives and evicts entries.
///
/// Direct mutation methods change shared state without tree invalidation. Their
/// caller retains lawful scheduling/invalidation ownership; the optional channel
/// is consumed by the container's ordinary Update. Input policy and raw geometry
/// are described by [`ConsoleConfig`].
pub struct Console {
    // The container and bodies share state; WidgetTree retains mounted widget values.
    id:               WidgetInternalId,
    pub(crate) state: Rc<RefCell<ConsoleState>>,

    // Same-tree ScrollArea wiring and local follow/manual-scroll state.
    scroll_area_id:           Option<NodeId>,
    pending_scroll_to_bottom: bool,
    // SPEC-HAL-305 INV-305-7 (draft) keeps manual-scroll policy with the container.
    manual_scroll:            bool,

    // Unbounded channel receiver and push/activity observation.
    update_rx:            Option<Receiver<ConsoleUpdate>>,
    last_push_count:      u64,
    has_pending_activity: bool,

    // Detect external scroll from targets before writing a pending tail target.
    last_set_target: f32,

    // Overlay Paint writes this local hit rectangle for later input.
    review_pill_rect: Cell<Option<RectF>>,

    // Review indicator state is forced visible/hidden by ordinary Update.
    indicator_alpha:   f32,
    indicator_timer:   f32,
    indicator_hovered: bool,

    // Horizontal reset is consumed with the next pending tail request.
    pending_horizontal_reset: bool,

    // The Escape branch uses selection_auto_review to leave selection-triggered Review.
    selection_dragging:    bool,
    selection_auto_review: bool,
}

impl Console {
    /// Creates an empty Console using [`ConsoleConfig::default`].
    ///
    /// Starts in Live mode with initial tail-follow and activity flags set; construction
    /// alone does not mount or wire a body.
    pub fn new() -> Self {
        Self::with_config(ConsoleConfig::default())
    }

    /// Creates shared empty entry/view state using the supplied raw `config`.
    ///
    /// No configuration validation or normalization is performed. A zero capacity is
    /// accepted, but pushing into that buffer later panics in underlying storage.
    pub fn with_config(config: ConsoleConfig) -> Self {
        Self {
            id:                       WidgetInternalId::new(),
            state:                    Rc::new(RefCell::new(ConsoleState::new(config))),
            scroll_area_id:           None,
            pending_scroll_to_bottom: true,
            manual_scroll:            false,
            update_rx:                None,
            last_push_count:          0,
            has_pending_activity:     true,
            last_set_target:          0.0,
            review_pill_rect:         Cell::new(None),
            indicator_alpha:          0.0,
            indicator_timer:          0.0,
            indicator_hovered:        false,
            pending_horizontal_reset: false,
            selection_dragging:       false,
            selection_auto_review:    false,
        }
    }

    /// Replaces the live ring with an empty ring of `capacity` and stores that capacity.
    ///
    /// Existing live lines are discarded. Other state, including counters, review
    /// snapshot, selection and measured width, is retained. Zero is accepted but a
    /// later push into it panics. This builder does not invalidate a mounted tree.
    pub fn with_capacity(self, capacity: usize) -> Self {
        {
            let mut state = self.state.borrow_mut();
            state.config.capacity = capacity;
            state.lines = SlidingWindow::new(capacity);
        }
        self
    }

    pub(crate) fn uses_horizontal_scroll(&self) -> bool {
        self.state.borrow().config.overflow == ConsoleOverflowMode::HorizontalScroll
    }

    /// Creates another [`ConsoleBody`] sharing this container's retained state.
    ///
    /// Does not mount a widget, create a ScrollArea or wire node IDs. Ordinary typed
    /// composition already performs that wiring for a Console.
    pub fn create_body(&self) -> ConsoleBody {
        ConsoleBody::new(Rc::clone(&self.state))
    }

    /// Returns this Console and a sender for a new unbounded update channel.
    ///
    /// Replaces any prior receiver, so older senders lose that receiver. Ordinary
    /// Update collects currently available messages before applying them in order.
    /// There is no channel capacity, bounded-drain or automatic wake guarantee.
    pub fn with_update_channel(mut self) -> (Self, crossbeam_channel::Sender<ConsoleUpdate>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.update_rx = Some(rx);
        (self, tx)
    }

    /// Stores the actual same-tree [`ScrollArea`] node used by this container.
    ///
    /// This low-level wiring method neither validates the node nor mounts a child.
    /// Ordinary typed composition supplies the node automatically.
    pub fn set_scroll_area(&mut self, id: NodeId) {
        self.scroll_area_id = Some(id);
    }

    /// Appends an owned entry to live storage and increments its push counter.
    ///
    /// At capacity the oldest live entry is evicted. The review snapshot is independent.
    /// No widget-tree invalidation is requested; the caller owns lawful scheduling.
    ///
    /// # Panics
    ///
    /// Panics when pushing into the existing zero-capacity storage.
    pub fn push_line(&self, line: ConsoleLine) {
        let mut state = self.state.borrow_mut();
        // SPEC-HAL-305 INV-305-0 and FORBID-305-5 (draft) bound live entries with the evicting ring.
        state.lines.push(line);
        state.push_count += 1;
    }

    /// Appends the entire `text` as one plain-style entry with optional `level`.
    ///
    /// Does not parse ANSI or split newline-delimited records. Uses [`Self::push_line`],
    /// including its storage panic and caller-owned invalidation obligations.
    pub fn push_text(&self, text: &str, level: Option<ConsoleLevel>) {
        self.push_line(ConsoleLine {
            spans: vec![ConsoleSpan {
                text:  text.to_string(),
                style: ConsoleStyle::default(),
            }],
            level,
        });
    }

    /// Replaces the live buffer with an empty buffer of its configured capacity.
    ///
    /// Retains push count, review snapshot, selection and measured width. It does not
    /// request tree invalidation or independently return a mounted review to Live.
    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        let capacity = state.config.capacity;
        state.lines = SlidingWindow::new(capacity);
    }

    /// Exact hit-test for wrap mode: collect visible lines, compute exact Y walk.
    /// Returns the content coordinates, settled font, wrap state and hit entry.
    fn hit_test_at(
        &self,
        local_pos: (f32, f32),
        text_engine: &mut dyn crate::core::text_engine::TextEngine,
    ) -> (f32, f32, UiText, bool, usize, f32, Option<ConsoleLine>) {
        let state = self.state.borrow();
        let content_x = local_pos.0 + state.scroll_x - state.config.padding_left;
        let content_y = local_pos.1 + state.scroll_y;
        let font = state.text_font;
        let is_wrap = state.config.overflow == ConsoleOverflowMode::Wrap;
        let row_h = state.config.row_height;
        let line_count = state.effective_line_count();
        let visible_range = state.visible_range;
        let available_width = (state.viewport_w - state.config.padding_left).max(1.0);

        if !is_wrap {
            // Fixed height: simple O(1).
            let ei = (content_y / row_h).floor().max(0.0) as usize;
            let ei = ei.min(line_count.saturating_sub(1));
            let entry_top_y = ei as f32 * row_h;
            let line = match &state.snapshot {
                Some(snap) => snap.get(ei).cloned(),
                None => state.lines.get(ei).cloned(),
            };
            return (content_x, content_y, font, is_wrap, ei, entry_top_y, line);
        }

        // Wrap mode: collect visible lines, drop state, walk with exact heights.
        let (first, last, _) = visible_range;
        let first = first.min(line_count);
        let last = last.min(line_count);

        let mut visible_lines: Vec<(usize, ConsoleLine)> = Vec::new();
        for i in first..last {
            let line = match &state.snapshot {
                Some(snap) => snap.get(i).cloned(),
                None => state.lines.get(i).cloned(),
            };

            if let Some(line) = line {
                visible_lines.push((i, line));
            }
        }

        drop(state);

        let (ei, entry_top_y) = entry_index_from_y_exact(content_y, line_count, true, row_h, visible_range, &visible_lines, available_width, font, text_engine);

        let line = visible_lines.iter().find(|(idx, _)| *idx == ei).map(|(_, l)| l.clone());

        (content_x, content_y, font, is_wrap, ei, entry_top_y, line)
    }

    /// Stores raw `size`, sets row height to `ceil(size + 4)` and resets width/height geometry.
    ///
    /// Updates the wrap estimates or current fixed-height oracle as applicable. Does
    /// not validate the size or request immediate tree invalidation; the caller owns
    /// lawful scheduling.
    pub fn set_font_size(&self, size: f32) {
        let mut state = self.state.borrow_mut();
        state.config.font_size = size;
        state.text_font.size = size;
        state.config.row_height = (size + 4.0).ceil();
        state.topology_stamp += 1;
        state.max_content_width = 0.0;
        let new_row_h = state.config.row_height;

        if state.config.overflow == ConsoleOverflowMode::Wrap {
            state.reset_wrap_row_heights();
        } else if state.row_heights.fixed_height().is_some() {
            state.row_heights.set_fixed_height(new_row_h);
        }
    }
}

impl Default for Console {
    /// Creates the same empty, default-configured Console as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

// Resolve an entry from content-space Y using exact visible wrap measurements.
// Fixed rows use division. Callers clone required entries and release state borrows
// before invoking text measurement; returns the entry index and its top Y.
fn entry_index_from_y_exact(
    content_y: f32,
    line_count: usize,
    is_wrap: bool,
    fixed_row_height: f32,
    visible_range: (usize, usize, f32),
    visible_lines: &[(usize, ConsoleLine)],
    available_width: f32,
    font: UiText,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> (usize, f32) {
    if line_count == 0 {
        return (0, 0.0);
    }

    if !is_wrap {
        let ei = (content_y / fixed_row_height).floor().max(0.0) as usize;
        let ei = ei.min(line_count.saturating_sub(1));
        return (ei, ei as f32 * fixed_row_height);
    }

    // Walk visible entries with exact heights.
    let (_, _, first_y_offset) = visible_range;
    let mut y = first_y_offset;

    for (idx, line) in visible_lines {
        let wrapped = compute_wrapped_lines(line, available_width, font, text_engine);
        let exact_h = wrapped.len().max(1) as f32 * fixed_row_height;

        if content_y < y + exact_h {
            return (*idx, y);
        }
        y += exact_h;
    }

    // Click below all visible entries — return last one.
    if let Some((idx, _)) = visible_lines.last() {
        (*idx, y - fixed_row_height)
    } else {
        let ei = (content_y / fixed_row_height).floor().max(0.0) as usize;
        let ei = ei.min(line_count.saturating_sub(1));
        (ei, ei as f32 * fixed_row_height)
    }
}

/// A segment of text within a wrapped visual line.
#[derive(Clone)]
pub(crate) struct WrappedSegment {
    span_index: usize,
    byte_start: usize,
    byte_end:   usize,
    x_offset:   f32,
    width:      f32,
}

/// A single visual line within a wrapped entry.
#[derive(Clone)]
pub(crate) struct WrappedLine {
    segments: Vec<WrappedSegment>,
}

// HAL344: cache exact shaped text with its last-used paint generation. The caller
// clears on font-size changes and trims old generations before each Paint.
struct CachedConsoleRun {
    run:   crate::core::text_engine::GlyphRun,
    r#gen: u64,
}

const CONSOLE_SHAPE_CACHE_MAX_ENTRIES: usize = 4096;

#[derive(Hash, Eq, PartialEq)]
struct ConsoleWrapCacheKey {
    available_width_bits: u32,
    font_size_bits:       u32,
    spans:                String,
}

struct CachedWrappedConsoleLine {
    lines: Vec<WrappedLine>,
    r#gen: u64,
}

fn trim_console_shape_cache(cache: &mut std::collections::HashMap<String, CachedConsoleRun>) {
    if cache.len() <= CONSOLE_SHAPE_CACHE_MAX_ENTRIES {
        return;
    }

    let remove_count = cache.len() - CONSOLE_SHAPE_CACHE_MAX_ENTRIES;
    let mut oldest: Vec<(String, u64)> = cache.iter().map(|(key, entry)| (key.clone(), entry.r#gen)).collect();
    oldest.sort_unstable_by_key(|(_, generation)| *generation);

    for (key, _) in oldest.into_iter().take(remove_count) {
        cache.remove(&key);
    }
}

fn console_wrap_cache_key(line: &ConsoleLine, available_width: f32, font_size: f32) -> ConsoleWrapCacheKey {
    let mut spans = String::new();
    spans.push_str(&line.spans.len().to_string());
    spans.push('|');
    for span in &line.spans {
        spans.push_str(&span.text.len().to_string());
        spans.push(':');
        spans.push_str(&span.text);
        spans.push('|');
    }

    ConsoleWrapCacheKey {
        available_width_bits: available_width.to_bits(),
        font_size_bits: font_size.to_bits(),
        spans,
    }
}

// Reuse a cached shape width and stamp this paint generation; shape only on a miss.
fn cached_shape_width(
    cache: &mut std::collections::HashMap<String, CachedConsoleRun>,
    r#gen: u64,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    text: &str,
    font: UiText,
) -> f32 {
    if let Some(entry) = cache.get_mut(text) {
        entry.r#gen = r#gen;
        return entry.run.width;
    }

    let run = font.shape(text_engine, text);
    let width = run.width;
    cache.insert(text.to_string(), CachedConsoleRun { run, r#gen });
    width
}

// Return an owned run so the caller does not retain a borrow into the shape cache.
fn cached_shape(
    cache: &mut std::collections::HashMap<String, CachedConsoleRun>,
    r#gen: u64,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    text: &str,
    font: UiText,
) -> crate::core::text_engine::GlyphRun {
    if let Some(entry) = cache.get_mut(text) {
        entry.r#gen = r#gen;
        return entry.run.clone();
    }

    let run = font.shape(text_engine, text);
    cache.insert(text.to_string(), CachedConsoleRun { run: run.clone(), r#gen });
    run
}

// Cold hit-test/measurement callers use the same wrap decisions with a temporary cache.
fn compute_wrapped_lines(
    line: &ConsoleLine,
    available_width: f32,
    font: UiText,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> Vec<WrappedLine> {
    let mut throwaway = std::collections::HashMap::new();
    compute_wrapped_lines_cached(line, available_width, font, text_engine, &mut throwaway, 0)
}

// Shared wrap algorithm: measure words/whitespace through the exact-text shape cache.
fn compute_wrapped_lines_cached(
    line: &ConsoleLine,
    available_width: f32,
    font: UiText,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    cache: &mut std::collections::HashMap<String, CachedConsoleRun>,
    r#gen: u64,
) -> Vec<WrappedLine> {
    let mut lines: Vec<WrappedLine> = Vec::new();
    let mut current_line = WrappedLine { segments: Vec::new() };
    let mut x = 0.0_f32;

    for (span_idx, span) in line.spans.iter().enumerate() {
        let span_text = &span.text;
        let mut pos = 0_usize;

        while pos < span_text.len() {
            let remaining = &span_text[pos..];
            let word_end = remaining.find(char::is_whitespace).unwrap_or(remaining.len());

            if word_end > 0 {
                let word = &remaining[..word_end];
                let word_width = cached_shape_width(cache, r#gen, text_engine, word, font);

                if x > 0.0 && x + word_width > available_width {
                    lines.push(std::mem::replace(&mut current_line, WrappedLine { segments: Vec::new() }));
                    x = 0.0;
                }

                current_line.segments.push(WrappedSegment {
                    span_index: span_idx,
                    byte_start: pos,
                    byte_end:   pos + word_end,
                    x_offset:   x,
                    width:      word_width,
                });
                x += word_width;
                pos += word_end;
            }

            if pos >= span_text.len() {
                break;
            }

            let remaining = &span_text[pos..];
            let ws_end = remaining.find(|c: char| !c.is_whitespace()).unwrap_or(remaining.len());

            if ws_end > 0 {
                let ws = &remaining[..ws_end];
                let ws_width = cached_shape_width(cache, r#gen, text_engine, ws, font);

                current_line.segments.push(WrappedSegment {
                    span_index: span_idx,
                    byte_start: pos,
                    byte_end:   pos + ws_end,
                    x_offset:   x,
                    width:      ws_width,
                });
                x += ws_width;
                pos += ws_end;
            }
        }
    }

    lines.push(current_line);
    if lines.is_empty() {
        lines.push(WrappedLine { segments: Vec::new() });
    }

    lines
}

fn console_scene_run(text: &str, width: f32, font_size: f32, metrics: crate::core::text_engine::TextMetrics) -> crate::core::text_engine::GlyphRun {
    crate::core::text_engine::GlyphRun {
        binding: None,
        clusters: Vec::new(),
        glyphs: Vec::new(),
        width,
        height: metrics.line_height,
        text: text.to_string(),
        font_size,
        ascent: metrics.ascent,
        descent: metrics.descent,
    }
}

fn cached_wrapped_lines(
    line: &ConsoleLine,
    available_width: f32,
    font: UiText,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    shape_cache: &mut std::collections::HashMap<String, CachedConsoleRun>,
    wrap_cache: &mut std::collections::HashMap<ConsoleWrapCacheKey, CachedWrappedConsoleLine>,
    r#gen: u64,
) -> Vec<WrappedLine> {
    let key = console_wrap_cache_key(line, available_width, font.size);

    if let Some(entry) = wrap_cache.get_mut(&key) {
        entry.r#gen = r#gen;
        return entry.lines.clone();
    }

    let lines = compute_wrapped_lines_cached(line, available_width, font, text_engine, shape_cache, r#gen);
    wrap_cache.insert(key, CachedWrappedConsoleLine { lines: lines.clone(), r#gen });
    lines
}

// Resolve a raw entry byte offset from wrapped-row and segment hit geometry.
fn byte_offset_in_wrapped_entry(
    line: &ConsoleLine,
    content_x: f32,
    within_entry_y: f32,
    available_width: f32,
    base_line_height: f32,
    font: UiText,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> usize {
    let wrapped = compute_wrapped_lines(line, available_width, font, text_engine);
    let target_line = (within_entry_y / base_line_height).floor().max(0.0) as usize;
    let target_line = target_line.min(wrapped.len().saturating_sub(1));

    let span_byte_starts: Vec<usize> = {
        let mut offsets = Vec::with_capacity(line.spans.len());
        let mut cum = 0_usize;

        for span in &line.spans {
            offsets.push(cum);
            cum += span.text.len();
        }
        offsets
    };

    let wline = &wrapped[target_line];

    if wline.segments.is_empty() {
        return line.spans.iter().map(|s| s.text.len()).sum();
    }

    for seg in &wline.segments {
        if content_x < seg.x_offset + seg.width {
            let local_x = content_x - seg.x_offset;
            let seg_text = &line.spans[seg.span_index].text[seg.byte_start..seg.byte_end];
            let run = font.shape(text_engine, seg_text);
            let off = hit_test_run(&run, local_x);
            return span_byte_starts[seg.span_index] + seg.byte_start + off;
        }
    }

    let last = wline.segments.last().unwrap();
    span_byte_starts[last.span_index] + last.byte_end
}

// Extract available endpoint ranges as plain text, joining included entries with newlines.
fn extract_selection_text(selection: &ConsoleTextSelection, get_line: impl Fn(usize) -> Option<ConsoleLine>) -> String {
    let (start, end) = selection.ordered();
    let mut result = String::new();

    for i in start.entry_index..=end.entry_index {
        let line = match get_line(i) {
            Some(l) => l,
            None => continue,
        };
        let full_text: String = line.spans.iter().map(|s| s.text.as_str()).collect();
        let slice_start = if i == start.entry_index { start.byte_offset } else { 0 };
        let slice_end = if i == end.entry_index { end.byte_offset } else { full_text.len() };
        let slice_start = slice_start.min(full_text.len());
        let slice_end = slice_end.min(full_text.len());

        if let Some(s) = full_text.get(slice_start..slice_end) {
            if !result.is_empty() {
                result.push('\n');
            }
            result.push_str(s);
        }
    }

    result
}

impl Widget for Console {
    /// Caches the finite viewport and settles the existing child/scroll geometry.
    ///
    /// Keeps the last positive finite viewport height during loose measurement, dirties
    /// content geometry before child Layout, then detects manual scroll before changing
    /// tail targets. Manual review clones the live window; push observation and pending
    /// tail/horizontal-reset requests retain their existing one-shot ordering.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let w = constraints.max_width;

        // Store viewport height for ConsoleBody's visible range computation.
        // ConsoleBody receives unbounded max_height from ScrollArea — that is
        // the content constraint, NOT the viewport. The viewport is Console's
        // own height.
        //
        // Mirror List (INV-LIST2-VIEWPORT-SIZED-WIDGET): adopt only a finite,
        // positive viewport height. During a Flex natural-size measure pass
        // (INV-FLEX-MEASURE-UNBOUNDED) the parent forwards max_height = INFINITY;
        // keep the last known viewport so the rest of layout — including the
        // auto-scroll target — never operates on a bogus height (which would
        // collapse the scroll target to 0).
        let wrap_width_changed = {
            let mut state = self.state.borrow_mut();
            let font = cx.theme.ui_text(state.config.font_size, DesktopFont::Mono);
            let font_changed = state.text_font != font;
            if font_changed {
                state.text_font = font;
                state.max_content_width = 0.0;
            }
            let width_changed = state.config.overflow == ConsoleOverflowMode::Wrap && (font_changed || (state.viewport_w - w).abs() > 0.5);

            if constraints.max_height.is_finite() && constraints.max_height > 0.0 {
                state.viewport_h = constraints.max_height;
            }

            state.viewport_w = w;
            width_changed
        };
        let h = self.state.borrow().viewport_h;

        let (wrap_geometry_changed, height_correction_pending) = {
            let mut state = self.state.borrow_mut();
            let geometry_changed = state.config.overflow == ConsoleOverflowMode::Wrap && state.sync_wrap_row_heights(wrap_width_changed);
            let correction_pending = state.wrap_height_correction_pending;
            state.wrap_height_correction_pending = false;
            (geometry_changed, correction_pending)
        };

        if height_correction_pending && !self.manual_scroll {
            self.pending_scroll_to_bottom = true;
        }

        // Decide whether the subtree needs fresh content geometry before laying
        // it out. Dirtying it after this point would leave retained paint with
        // invalid completed geometry.
        let content_changed = self.state.borrow().push_count != self.last_push_count;

        if self.pending_scroll_to_bottom || (content_changed && !self.manual_scroll) || wrap_geometry_changed {
            if let Some(sa_id) = self.scroll_area_id {
                cx.tree.mark_layout_dirty(sa_id);
                for child_id in cx.tree.children(sa_id) {
                    cx.tree.mark_layout_dirty(child_id);
                }
            }
        }

        // Layout ScrollArea child.
        if !children.is_empty() {
            let body_constraints = Constraints::new(w, w, h, h);
            cx.layout_child(children[0], body_constraints);
            cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        // Auto-scroll needs a viewport height. `h` is the CACHED viewport (kept
        // from the last finite pass above), so it remains valid even when THIS
        // pass is an unbounded Flex measure — and that is exactly the pass a
        // streamed-line relayout arrives on, so the scroll logic must run then,
        // not be skipped. Bail only before any finite viewport has ever been
        // seen (cached h still 0), when there is nothing to scroll to yet.
        if h <= 0.0 {
            return LayoutResult::fit(Size::new(w, h));
        }

        // Detect manual targets before writing any tail target. New push observation
        // only schedules following outside manual review, then pending work is consumed.
        // Reversing that order would overwrite the user's target before detection.

        // Skip manual detection while a pending tail request will replace stale targets.
        if !self.pending_scroll_to_bottom {
            if let Some(sa_id) = self.scroll_area_id {
                if let Some(node) = cx.tree.node(sa_id) {
                    if let Some(sa) = node.widget.as_any().downcast_ref::<ScrollArea>() {
                        let target_y = sa.target_scroll_y();
                        self.state.borrow_mut().scroll_x = sa.target_scroll_x();

                        let state = self.state.borrow();
                        let content_h = if state.config.overflow == ConsoleOverflowMode::Wrap {
                            state.total_content_height()
                        } else {
                            state.effective_line_count() as f32 * state.config.row_height
                        };
                        let max_scroll = (content_h - h).max(0.0);
                        let at_bottom = max_scroll < 1.0 || (max_scroll - target_y) < state.config.row_height * 1.5;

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

        // Enter Review with an independent full-window clone; no live storage is shared.
        if self.manual_scroll {
            let view_mode = self.state.borrow().view_mode;
            if view_mode == ConsoleViewMode::Live {
                let mut state = self.state.borrow_mut();
                // SPEC-HAL-305 INV-305-11 (draft) separates the snapshot's entries from the live ring.
                let entries: Vec<ConsoleLine> = state.lines.iter().cloned().collect();
                let count = entries.len();
                state.snapshot_push_count = state.push_count;
                state.snapshot = Some(entries);
                state.view_mode = ConsoleViewMode::Review;

                // Reset virtualization indices for snapshot dimensions.
                state.sorted_indices.clear();
                state.sorted_indices.extend(0..count);
                state.topology_stamp += 1;
                drop(state);

                self.indicator_alpha = 1.0;
                self.indicator_timer = 2.0;
                self.indicator_hovered = false;
            }
        }

        // Observe push count even when the ring's entry count stays at capacity.
        {
            let state = self.state.borrow();
            let push_count = state.push_count;
            drop(state);

            // SPEC-HAL-305 INV-305-12 (draft) arms automatic tail-follow on a new push count.
            if push_count != self.last_push_count {
                self.last_push_count = push_count;
                if !self.manual_scroll {
                    self.pending_scroll_to_bottom = true;
                }
            }
        }

        // Consume the pending tail request once, with any queued horizontal reset.
        if self.pending_scroll_to_bottom {
            self.pending_scroll_to_bottom = false;

            // Compute target FIRST, drop state borrow.
            let target = {
                let state = self.state.borrow();
                let content_h = if state.config.overflow == ConsoleOverflowMode::Wrap {
                    state.total_content_height()
                } else {
                    state.effective_line_count() as f32 * state.config.row_height
                };

                (content_h - h).max(0.0)
            }; // state dropped here.

            // Capture horizontal reset flag before clearing it.
            let do_horizontal_reset = self.pending_horizontal_reset;
            if do_horizontal_reset {
                self.pending_horizontal_reset = false;
            }

            // Execute scroll.
            if let Some(sa_id) = self.scroll_area_id {
                if let Some(node) = cx.tree.node_mut(sa_id) {
                    if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                        if do_horizontal_reset {
                            sa.scroll_to(0.0, target);
                        } else {
                            sa.scroll_to_y(target);
                        }

                        self.last_set_target = target;
                    }
                }
            }

            // Sync visible_range to match the new scroll position.
            {
                let mut state = self.state.borrow_mut();
                state.scroll_y = target;

                if do_horizontal_reset {
                    state.scroll_x = 0.0;
                }

                state.compute_visible_range();
            }
        }

        LayoutResult::fit(Size::new(w, h))
    }

    /// Paints the container's theme content background; [`ConsoleBody`] paints entries.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, 0, None);
    }

    /// Collects current channel messages and applies Line/Clear in receive order.
    ///
    /// Marks Layout for active following or Paint during manual review when channel
    /// activity occurred. Sets the indicator visible throughout Review and hidden in
    /// Live; it does not impose a bounded drain or add a wake mechanism.
    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {
        self.has_pending_activity = false;

        // Drain update channel.
        let updates: Vec<ConsoleUpdate> = self.update_rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();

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

        // New lines request tail following only outside manual review.
        if new_lines && !self.manual_scroll {
            self.pending_scroll_to_bottom = true;
        }

        // Channel activity owns the current invalidation choice.
        if self.has_pending_activity {
            if self.manual_scroll {
                _cx.invalidate_paint();
            } else {
                _cx.invalidate_layout();
            }
        }

        if self.state.borrow().view_mode == ConsoleViewMode::Review {
            // Review keeps its existing resume cue visible; Live hides it.
            self.indicator_alpha = 1.0;
            self.indicator_timer = 0.0;
        } else {
            self.indicator_alpha = 0.0;
            self.indicator_timer = 0.0;
        }
    }

    /// Reports current continuous/pending animation demand.
    ///
    /// Includes `config.live` (true by default), activity/tail requests, review indicator,
    /// selection drag and queued messages. It is not a zero-idle-work guarantee.
    fn needs_animation(&self) -> bool {
        self.state.borrow().config.live
            || self.has_pending_activity
            || self.pending_scroll_to_bottom
            || self.indicator_alpha > 0.001
            || self.indicator_timer > 0.0
            || self.selection_dragging
            || self.update_rx.as_ref().map_or(false, |rx| !rx.is_empty())
    }

    /// Handles the existing console resume, selection and clipboard input branches.
    ///
    /// Target/Bubble pointer input manages the painted review pill and, for selection
    /// policies, primary-button text selection/drag capture, Shift anchoring and
    /// word/entry selection. Move updates state without consuming the event; primary
    /// Up releases an active drag. Target nonrepeat keys retain resume/font-size and
    /// local selection-clear behavior. Platform-modified Text events supply Copy and
    /// SelectAll. Framework routing still owns actual Focus/Capture and reserved keys;
    /// this method grants no input authority of its own.
    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let policy = self.state.borrow().config.policy;
        let is_selectable = policy == ConsolePolicy::Selectable || policy == ConsolePolicy::Interactive;

        match event {
            // ── PointerDown ──
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == crate::core::event::PointerEventKind::Down => {
                // Pill hit handling precedes the primary-button selection check.
                if self.state.borrow().view_mode == ConsoleViewMode::Review {
                    if let Some(indicator_rect) = self.review_pill_rect.get() {
                        let (lx, ly) = pe.local_pos;

                        if lx >= indicator_rect.x
                            && lx <= indicator_rect.x + indicator_rect.width
                            && ly >= indicator_rect.y
                            && ly <= indicator_rect.y + indicator_rect.height
                        {
                            self.manual_scroll = false;
                            self.pending_scroll_to_bottom = true;

                            {
                                let mut state = self.state.borrow_mut();
                                state.snapshot = None;
                                state.view_mode = ConsoleViewMode::Live;
                                state.topology_stamp += 1;
                                state.max_content_width = 0.0;

                                state.text_selection = None;
                            }

                            self.indicator_alpha = 0.0;
                            self.indicator_timer = 0.0;
                            self.indicator_hovered = false;
                            self.pending_horizontal_reset = true;
                            self.selection_dragging = false;
                            self.selection_auto_review = false;

                            _cx.invalidate_layout();

                            return true;
                        }
                    }
                }

                // 2. Selection start (Selectable, primary button).
                if is_selectable && pe.button == Some(PointerButton::Primary) {
                    let (content_x, cy_val, font, is_wrap, entry_index, entry_top_y, line) = self.hit_test_at(pe.local_pos, _cx.text_engine());

                    let byte_offset = if let Some(ref line) = line {
                        if is_wrap {
                            let state = self.state.borrow();
                            let within_y = cy_val - entry_top_y;
                            let available_width = (state.viewport_w - state.config.padding_left).max(1.0);
                            let base_lh = state.config.row_height;
                            drop(state);

                            byte_offset_in_wrapped_entry(line, content_x, within_y, available_width, base_lh, font, _cx.text_engine())
                        } else {
                            let mut cum_x = 0.0_f32;
                            let mut cum_bytes = 0_usize;
                            let mut found = None;
                            for span in &line.spans {
                                let run = font.shape(_cx.text_engine(), &span.text);

                                if content_x < cum_x + run.width {
                                    let off = hit_test_run(&run, content_x - cum_x);
                                    found = Some(cum_bytes + off);
                                    break;
                                }

                                cum_x += run.width;
                                cum_bytes += span.text.len();
                            }

                            found.unwrap_or(cum_bytes)
                        }
                    } else {
                        0
                    };

                    let pos = ConsoleTextPosition { entry_index, byte_offset };

                    let selection = if pe.modifiers.shift {
                        let existing = self.state.borrow().text_selection.clone();

                        match existing {
                            Some(sel) => ConsoleTextSelection {
                                anchor: sel.anchor,
                                head:   pos,
                            },
                            None => ConsoleTextSelection { anchor: pos, head: pos },
                        }
                    } else {
                        ConsoleTextSelection { anchor: pos, head: pos }
                    };

                    self.state.borrow_mut().text_selection = Some(selection);
                    self.selection_dragging = true;
                    _cx.capture_pointer(PointerButton::Primary);

                    // Auto-enter Review mode for selection stability.
                    if self.state.borrow().view_mode == ConsoleViewMode::Live {
                        let mut state = self.state.borrow_mut();
                        let entries: Vec<ConsoleLine> = state.lines.iter().cloned().collect();
                        let count = entries.len();
                        state.snapshot_push_count = state.push_count;
                        state.snapshot = Some(entries);
                        state.view_mode = ConsoleViewMode::Review;
                        state.sorted_indices.clear();
                        state.sorted_indices.extend(0..count);
                        state.topology_stamp += 1;
                        self.selection_auto_review = true;
                        self.manual_scroll = true;
                        _cx.invalidate_layout();
                    }

                    return true;
                }

                false
            }

            // Word selection uses the same content-space hit geometry.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == crate::core::event::PointerEventKind::DoubleClick =>
            {
                if !is_selectable || pe.button != Some(PointerButton::Primary) {
                    return false;
                }

                let (content_x, cy_val, font, is_wrap, entry_index, entry_top_y, line) = self.hit_test_at(pe.local_pos, _cx.text_engine());

                if let Some(ref line) = line {
                    let full_text: String = line.spans.iter().map(|s| s.text.as_str()).collect();

                    let byte_offset = if is_wrap {
                        let state = self.state.borrow();
                        let within_y = cy_val - entry_top_y;
                        let available_width = (state.viewport_w - state.config.padding_left).max(1.0);
                        let base_lh = state.config.row_height;
                        drop(state);

                        byte_offset_in_wrapped_entry(line, content_x, within_y, available_width, base_lh, font, _cx.text_engine())
                    } else {
                        let mut cum_x = 0.0_f32;
                        let mut cum_bytes = 0_usize;
                        let mut found = full_text.len();
                        for span in &line.spans {
                            let run = font.shape(_cx.text_engine(), &span.text);

                            if content_x < cum_x + run.width {
                                found = cum_bytes + hit_test_run(&run, content_x - cum_x);
                                break;
                            }

                            cum_x += run.width;
                            cum_bytes += span.text.len();
                        }

                        found
                    };

                    let (word_start, word_end) = find_word_boundaries(&full_text, byte_offset);

                    let selection = ConsoleTextSelection {
                        anchor: ConsoleTextPosition {
                            entry_index,
                            byte_offset: word_start,
                        },
                        head:   ConsoleTextPosition {
                            entry_index,
                            byte_offset: word_end,
                        },
                    };

                    self.state.borrow_mut().text_selection = Some(selection);
                    self.selection_dragging = false;

                    return true;
                }

                false
            }

            // Entry selection spans its concatenated text bytes.
            Event::Pointer(pe)
                if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == crate::core::event::PointerEventKind::TripleClick =>
            {
                if !is_selectable || pe.button != Some(PointerButton::Primary) {
                    return false;
                }

                let (_, _, _, _, entry_index, _, line) = self.hit_test_at(pe.local_pos, _cx.text_engine());
                let total_bytes = line.as_ref().map(|l| l.spans.iter().map(|s| s.text.len()).sum::<usize>()).unwrap_or(0);

                let selection = ConsoleTextSelection {
                    anchor: ConsoleTextPosition { entry_index, byte_offset: 0 },
                    head:   ConsoleTextPosition {
                        entry_index,
                        byte_offset: total_bytes,
                    },
                };

                self.state.borrow_mut().text_selection = Some(selection);
                self.selection_dragging = false;

                true
            }

            // Hover and drag updates intentionally leave Move unconsumed.
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == crate::core::event::PointerEventKind::Move => {
                // Indicator hover (existing).
                if self.state.borrow().view_mode == ConsoleViewMode::Review {
                    self.indicator_timer = 2.0;
                    self.indicator_alpha = 1.0;

                    if let Some(indicator_rect) = self.review_pill_rect.get() {
                        let (lx, ly) = pe.local_pos;
                        self.indicator_hovered = lx >= indicator_rect.x
                            && lx <= indicator_rect.x + indicator_rect.width
                            && ly >= indicator_rect.y
                            && ly <= indicator_rect.y + indicator_rect.height;
                    }
                }

                // Selection drag.
                if self.selection_dragging && is_selectable {
                    let (content_x, cy_val, font, is_wrap, entry_index, entry_top_y, line) = self.hit_test_at(pe.local_pos, _cx.text_engine());

                    let byte_offset = if let Some(ref line) = line {
                        if is_wrap {
                            let state = self.state.borrow();
                            let within_y = cy_val - entry_top_y;
                            let available_width = (state.viewport_w - state.config.padding_left).max(1.0);
                            let base_lh = state.config.row_height;
                            drop(state);

                            byte_offset_in_wrapped_entry(line, content_x, within_y, available_width, base_lh, font, _cx.text_engine())
                        } else {
                            let mut cum_x = 0.0_f32;
                            let mut cum_bytes = 0_usize;
                            let mut found = None;
                            for span in &line.spans {
                                let run = font.shape(_cx.text_engine(), &span.text);

                                if content_x < cum_x + run.width {
                                    let off = hit_test_run(&run, content_x - cum_x);
                                    found = Some(cum_bytes + off);
                                    break;
                                }

                                cum_x += run.width;
                                cum_bytes += span.text.len();
                            }

                            found.unwrap_or(cum_bytes)
                        }
                    } else {
                        0
                    };

                    let pos = ConsoleTextPosition { entry_index, byte_offset };
                    let mut state = self.state.borrow_mut();

                    if let Some(ref mut sel) = state.text_selection {
                        sel.head = pos;
                    }
                }

                false
            }

            // Let the existing scroll owner handle scrolling during a drag.
            Event::Pointer(pe) if matches!(pe.kind, crate::core::event::PointerEventKind::Scroll { .. }) => false,

            // Only a primary Up ends and releases an active selection drag.
            Event::Pointer(pe) if (phase == EventPhase::Target || phase == EventPhase::Bubble) && pe.kind == crate::core::event::PointerEventKind::Up => {
                if self.selection_dragging && pe.button == Some(PointerButton::Primary) {
                    self.selection_dragging = false;
                    _cx.release_pointer();
                    return true;
                }

                false
            }

            // Retain Target/nonrepeat key admission; routing owns reserved keys.
            Event::Key(ke) if phase == EventPhase::Target && ke.is_down && !ke.is_repeat => {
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

                            state.text_selection = None;
                        }

                        self.indicator_alpha = 0.0;
                        self.indicator_timer = 0.0;
                        self.indicator_hovered = false;
                        self.pending_horizontal_reset = true;
                        self.selection_dragging = false;
                        self.selection_auto_review = false;

                        _cx.invalidate_layout();

                        true
                    }
                    KeyCode::Escape => {
                        let mut state = self.state.borrow_mut();

                        if state.text_selection.is_some() {
                            state.text_selection = None;

                            // Return to Live if Review was entered for selection.
                            if self.selection_auto_review {
                                state.snapshot = None;
                                state.view_mode = ConsoleViewMode::Live;
                                state.topology_stamp += 1;
                                state.max_content_width = 0.0;
                                self.selection_auto_review = false;
                                self.manual_scroll = false;
                                self.pending_scroll_to_bottom = true;
                                self.pending_horizontal_reset = true;
                                _cx.invalidate_layout();
                            }

                            return true;
                        }

                        false
                    }
                    // Existing bracket-key size steps use the same raw size setter.
                    KeyCode::Character('[') => {
                        let current = self.state.borrow().config.font_size;
                        let sizes = [10.0_f32, 12.0, 14.0, 16.0, 18.0, 20.0];

                        if let Some(idx) = sizes.iter().rposition(|&s| s < current) {
                            self.set_font_size(sizes[idx]);
                        }

                        true
                    }
                    KeyCode::Character(']') => {
                        let current = self.state.borrow().config.font_size;
                        let sizes = [10.0_f32, 12.0, 14.0, 16.0, 18.0, 20.0];

                        if let Some(idx) = sizes.iter().position(|&s| s > current) {
                            self.set_font_size(sizes[idx]);
                        }

                        true
                    }
                    _ => false,
                }
            }
            // Platform-modified Text events provide Copy/SelectAll characters.
            Event::Text(text_event) if phase == EventPhase::Target => {
                if !is_selectable {
                    return false;
                }

                #[cfg(target_os = "macos")]
                let shortcut_mod = text_event.modifiers.meta;
                #[cfg(not(target_os = "macos"))]
                let shortcut_mod = text_event.modifiers.ctrl;

                if !shortcut_mod {
                    return false;
                }

                match text_event.text.as_str() {
                    "c" | "C" => {
                        let state = self.state.borrow();

                        if let Some(ref sel) = state.text_selection {
                            if !sel.is_empty() {
                                let text = extract_selection_text(sel, |i| match &state.snapshot {
                                    Some(snap) => snap.get(i).cloned(),
                                    None => state.lines.get(i).cloned(),
                                });
                                drop(state);

                                if !text.is_empty() {
                                    _cx.clipboard_set_text(&text);
                                }

                                return true;
                            }
                        }

                        false
                    }
                    "a" | "A" => {
                        let state = self.state.borrow();
                        let line_count = state.effective_line_count();

                        if line_count == 0 {
                            return false;
                        }

                        let last_idx = line_count - 1;
                        let last_line = match &state.snapshot {
                            Some(snap) => snap.get(last_idx).cloned(),
                            None => state.lines.get(last_idx).cloned(),
                        };
                        let last_byte = last_line.map(|l| l.spans.iter().map(|s| s.text.len()).sum::<usize>()).unwrap_or(0);

                        drop(state);

                        let selection = ConsoleTextSelection {
                            anchor: ConsoleTextPosition {
                                entry_index: 0,
                                byte_offset: 0,
                            },
                            head:   ConsoleTextPosition {
                                entry_index: last_idx,
                                byte_offset: last_byte,
                            },
                        };

                        self.state.borrow_mut().text_selection = Some(selection);

                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Requests ordinary scroll routing for this retained console subtree.
    fn wants_scroll(&self) -> bool {
        true
    }

    /// Requires container Layout when descendant scrolling changes its review/tail decisions.
    fn layout_depends_on_descendant_scroll(&self) -> bool {
        true
    }

    /// Requests a bounded main-axis viewport from the parent.
    ///
    /// The container derives viewport height and tail targets from that allocation;
    /// ScrollArea's unbounded content measurement is not a viewport height.
    fn needs_viewport_constraint(&self) -> bool {
        true
    }

    /// Returns this container's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Allows the framework to consider this container as a focus target.
    fn focusable(&self) -> bool {
        true
    }

    /// Includes the container in ordinary hit testing; routing still owns admission.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Paints the visible Review indicator and records its current hit geometry.
    ///
    /// Stores a local pill rectangle for subsequent input and registers the corresponding
    /// absolute overlay hit region. The label reports pushes since the snapshot; the
    /// text-native background and text keep their existing overlay order.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let state = self.state.borrow();

        if state.view_mode != ConsoleViewMode::Review || self.indicator_alpha < 0.01 {
            self.review_pill_rect.set(None);
            return;
        }

        let alpha = self.indicator_alpha;
        // SPEC-HAL-305 INV-305-14 (draft) displays pushes since the review snapshot.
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

        // Submit the pill's text-native background with its glyphs in the existing
        // overlay text pipeline, preserving their primitive/layer ownership.
        let accent = cx.theme.colors.accents.primary;
        let text_y = indicator_y + (indicator_h - (font_metrics.ascent + font_metrics.descent.abs())) / 2.0;
        let text_color = Color::WHITE.with_alpha(alpha);
        cx.scene.push_text_with_backgrounds(
            &count_run,
            indicator_x + pad_h,
            text_y,
            text_color,
            vec![TextBackgroundSpan {
                x_offset: -pad_h,
                y_offset: -(text_y - indicator_y),
                width:    indicator_w,
                height:   indicator_h,
                color:    accent.with_alpha(0.9 * alpha),
            }],
            LAYER_OVERLAY + 1,
            cx.scene_key,
        );

        // Cache LOCAL rect for hit-test + hover.
        let local_rect = RectF::new(indicator_x - rect.x, indicator_y - rect.y, indicator_w, indicator_h);
        self.review_pill_rect.set(Some(local_rect));

        // Overlay hit region for click priority over scrollbar.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       RectF::new(indicator_x, indicator_y, indicator_w, indicator_h),
            owner_abs_rect: rect,
            widget_id:      tree_widget_id,
        });
    }

    /// Returns `Console` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "Console"
    }
}

impl WidgetDowncast for Console {
    /// Borrows the concrete container for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows the concrete container for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

// Entry layout/paint child; shares retained data but keeps its own caches.

/// Retained entry layout/paint child sharing state with its [`Console`] container.
///
/// Obtain one through [`Console::create_body`]; ordinary typed composition mounts it
/// inside the container's ScrollArea. It uses container-supplied viewport geometry
/// and scroll synchronization for visible entries. SPEC-HAL-344's text/wrap caches
/// retain shapes and segmentation; Paint also records measured wrap heights for a
/// following Layout request rather than being a mutation-free pass.
pub struct ConsoleBody {
    // Shared entry/view state does not transfer mounted widget ownership.
    id:               WidgetInternalId,
    pub(crate) state: Rc<RefCell<ConsoleState>>,

    // HAL344: exact-text shapes are trimmed before Paint; insertions may grow this cache.
    shape_cache: RefCell<std::collections::HashMap<String, CachedConsoleRun>>,

    // Wrap geometry keys include exact text/span boundaries, width and font bits.
    wrap_cache: RefCell<std::collections::HashMap<ConsoleWrapCacheKey, CachedWrappedConsoleLine>>,

    // Each Paint advances the use generation; a face or size change clears both caches.
    shape_gen:   Cell<u64>,
    shaped_font: Cell<Option<UiText>>,

    // Paint-time height corrections request one following Layout from body Update.
    height_layout_pending: Cell<bool>,
}

impl ConsoleBody {
    pub(crate) fn new(state: Rc<RefCell<ConsoleState>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state,
            shape_cache: RefCell::new(std::collections::HashMap::new()),
            wrap_cache: RefCell::new(std::collections::HashMap::new()),
            shape_gen: Cell::new(0),
            shaped_font: Cell::new(None),
            height_layout_pending: Cell::new(false),
        }
    }
}

impl Widget for ConsoleBody {
    /// Computes entry extents and the visible range from shared viewport/scroll state.
    ///
    /// Wrap uses current estimated/measured entry heights. HorizontalScroll uses fixed
    /// row height and the largest measured width. The container supplies viewport height;
    /// the body's unbounded content constraint is not the viewport.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let mut state = self.state.borrow_mut();
        let viewport_width = constraints.max_width;
        let line_count = state.effective_line_count();
        let is_wrap = state.config.overflow == ConsoleOverflowMode::Wrap;

        // The container supplies viewport_h; ScrollArea's unbounded content height
        // must not replace it.
        if is_wrap {
            state.compute_visible_range();
            let content_h = state.total_content_height();

            LayoutResult::new(Size::new(viewport_width, content_h), Size::new(viewport_width, content_h))
        } else {
            // HorizontalScroll mode — existing fixed-height path.
            let content_h = line_count as f32 * state.config.row_height;
            state.compute_visible_range();

            let content_w = state.max_content_width.max(viewport_width);

            LayoutResult::new(Size::new(viewport_width, content_h), Size::new(content_w, content_h))
        }
    }

    /// Paints visible entries from the active live window or review snapshot.
    ///
    /// Resolves current theme/level colors and stored bold/dim effects through the
    /// existing text engine. HorizontalScroll draws span backgrounds; Wrap does not.
    /// Effective font changes clear caches, shape entries are trimmed before painting and
    /// wrap entries retain visible-generation use. Paint may add cache entries, update
    /// measured wrap heights/pending Layout, or increase measured horizontal width;
    /// it is not a pure/no-mutation pass.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let state = self.state.borrow();
        let row_h = state.config.row_height;
        let font = state.text_font;
        let pad_left = state.config.padding_left;
        let is_wrap = state.config.overflow == ConsoleOverflowMode::Wrap;

        // Advance the Paint generation and apply current font invalidation.
        // Shapes are trimmed before drawing; wrap segmentation retains recent use.
        let shape_gen = self.shape_gen.get().wrapping_add(1);
        self.shape_gen.set(shape_gen);
        let font_changed = self.shaped_font.replace(Some(font)) != Some(font);

        {
            let mut sc = self.shape_cache.borrow_mut();
            if font_changed {
                sc.clear();
            }

            trim_console_shape_cache(&mut sc);
        }

        {
            let mut wc = self.wrap_cache.borrow_mut();
            if font_changed {
                wc.clear();
            } else {
                wc.retain(|_, entry| entry.r#gen + 1 >= shape_gen);
            }
        }

        if state.effective_line_count() == 0 {
            return;
        }

        let (first, last, first_y_offset) = state.visible_range;
        let line_count = state.effective_line_count();
        let first = first.min(line_count);
        let last = last.min(line_count);

        if is_wrap {
            let sel_color = cx.theme.text_selection_color();
            let font_metrics = font.metrics(cx.text_engine);
            let text_y_offset = (row_h - (font_metrics.ascent + font_metrics.descent.abs())) / 2.0;
            let available_width = (rect.width - pad_left).max(1.0);

            // Collect visible entries, drop state borrow.
            struct VisEntry {
                index:     usize,
                line:      ConsoleLine,
                sel_range: Option<(usize, usize)>,
            }
            let mut vis_entries: Vec<VisEntry> = Vec::new();
            let first_y_offset_val = first_y_offset;

            for i in first..last {
                let line_ref = match &state.snapshot {
                    Some(snap) => snap.get(i).cloned(),
                    None => state.lines.get(i).cloned(),
                };

                if let Some(line) = line_ref {
                    let sel_range = state.text_selection.as_ref().and_then(|sel| {
                        // Selection coverage excludes empty endpoints, then limits
                        // contributing entries to the ordered endpoint range.
                        if sel.is_empty() {
                            return None;
                        }

                        let (s, e) = sel.ordered();

                        if i < s.entry_index || i > e.entry_index {
                            return None;
                        }

                        let sb = if i == s.entry_index { s.byte_offset } else { 0 };
                        let eb = if i == e.entry_index { e.byte_offset } else { usize::MAX };

                        Some((sb, eb))
                    });
                    vis_entries.push(VisEntry { index: i, line, sel_range });
                }
            }

            drop(state);

            // Reuse cached wrap segmentation and accumulate exact visible entry heights.
            let mut entry_y = rect.y + first_y_offset_val;
            let mut measured_heights = Vec::with_capacity(vis_entries.len());

            for vis in &vis_entries {
                let wrapped = {
                    let mut sc = self.shape_cache.borrow_mut();
                    let mut wc = self.wrap_cache.borrow_mut();
                    cached_wrapped_lines(&vis.line, available_width, font, cx.text_engine, &mut sc, &mut wc, shape_gen)
                };

                let exact_height = wrapped.len().max(1) as f32 * row_h;
                measured_heights.push((vis.index, exact_height));

                // SPEC-HAL-305 INV-305-4 (draft) resolves span color during body paint.
                let level_color = match vis.line.level {
                    Some(ConsoleLevel::Trace) => cx.theme.colors.typography.muted,
                    Some(ConsoleLevel::Debug) => cx.theme.colors.typography.secondary,
                    Some(ConsoleLevel::Info) => cx.theme.colors.typography.primary,
                    Some(ConsoleLevel::Warn) => cx.theme.desktop_warning_ink(),
                    Some(ConsoleLevel::Error) => cx.theme.desktop_error_ink(),
                    None => cx.theme.colors.typography.primary,
                };

                // Precompute span byte offsets.
                let span_byte_starts: Vec<usize> = {
                    let mut offsets = Vec::new();
                    let mut cum = 0_usize;

                    for span in &vis.line.spans {
                        offsets.push(cum);
                        cum += span.text.len();
                    }
                    offsets
                };

                for (line_idx, wrapped_line) in wrapped.iter().enumerate() {
                    let y = entry_y + line_idx as f32 * row_h;

                    for seg in &wrapped_line.segments {
                        let span = &vis.line.spans[seg.span_index];
                        let seg_text = &span.text[seg.byte_start..seg.byte_end];
                        let x = rect.x + pad_left + seg.x_offset;

                        let mut color = span.style.fg.unwrap_or(level_color);

                        // Bold changes the resolved color, not the font variant.
                        if span.style.bold {
                            color = color.lighten(0.2);
                        }

                        // Dim attenuates the resolved foreground alpha.
                        if span.style.dim {
                            color = color.with_alpha(color.a * 0.5);
                        }

                        let global_byte_start = span_byte_starts[seg.span_index] + seg.byte_start;
                        let global_byte_end = span_byte_starts[seg.span_index] + seg.byte_end;
                        let mut backgrounds = Vec::new();
                        let mut shaped_run = None;

                        if let Some((sel_start, sel_end)) = vis.sel_range {
                            if sel_end > global_byte_start && sel_start < global_byte_end {
                                let run = {
                                    let mut sc = self.shape_cache.borrow_mut();
                                    cached_shape(&mut sc, shape_gen, cx.text_engine, seg_text, font)
                                };

                                let os = sel_start.max(global_byte_start) - global_byte_start;
                                let oe = sel_end.min(global_byte_end) - global_byte_start;
                                let x0 = x_for_offset(&run, os);
                                let x1 = x_for_offset(&run, oe);

                                if (x1 - x0) > 0.01 {
                                    backgrounds.push(TextBackgroundSpan {
                                        x_offset: x0,
                                        y_offset: -(text_y_offset),
                                        width:    x1 - x0,
                                        height:   row_h,
                                        color:    sel_color,
                                    });
                                }

                                shaped_run = Some(run);
                            }
                        }

                        let run = shaped_run.unwrap_or_else(|| {
                            if font.font.is_some() {
                                cached_shape(&mut self.shape_cache.borrow_mut(), shape_gen, cx.text_engine, seg_text, font)
                            } else {
                                console_scene_run(seg_text, seg.width, font.size, font_metrics)
                            }
                        });

                        if backgrounds.is_empty() {
                            cx.text_engine.draw(&run, x, y + text_y_offset, color, CONSOLE_TEXT_LAYER, cx.scene);
                        } else {
                            cx.text_engine
                                .draw_with_backgrounds(&run, x, y + text_y_offset, color, backgrounds, CONSOLE_TEXT_LAYER, cx.scene);
                        }
                    }
                }

                entry_y += exact_height;
            }

            let mut state = self.state.borrow_mut();
            let mut changed = false;

            for (index, measured_height) in measured_heights {
                if (state.row_heights.height_at(index) - measured_height).abs() > 0.01 {
                    state.row_heights.set_height(index, measured_height);
                    changed = true;
                }
            }

            if changed {
                state.wrap_height_correction_pending = true;
                self.height_layout_pending.set(true);
            }

            return;
        }

        // ── HorizontalScroll mode ──
        let font_metrics = font.metrics(cx.text_engine);
        let text_y_offset = (row_h - (font_metrics.ascent + font_metrics.descent.abs())) / 2.0;
        let mut tracked_max_w: f32 = 0.0;

        let sel_color = cx.theme.text_selection_color();

        for i in first..last {
            let line = match &state.snapshot {
                Some(snap) => snap.get(i),
                None => state.lines.get(i),
            };

            if let Some(line) = line {
                let y = rect.y + i as f32 * row_h;
                // SPEC-HAL-305 FORBID-305-4 (draft) keeps level palette choice in the painter.
                let level_color = match line.level {
                    Some(ConsoleLevel::Trace) => cx.theme.colors.typography.muted,
                    Some(ConsoleLevel::Debug) => cx.theme.colors.typography.secondary,
                    Some(ConsoleLevel::Info) => cx.theme.colors.typography.primary,
                    Some(ConsoleLevel::Warn) => cx.theme.desktop_warning_ink(),
                    Some(ConsoleLevel::Error) => cx.theme.desktop_error_ink(),
                    None => cx.theme.colors.typography.primary,
                };

                let sel_range = state.text_selection.as_ref().and_then(|sel| {
                    // Selection coverage excludes empty endpoints, then limits
                    // contributing entries to the ordered endpoint range.
                    if sel.is_empty() {
                        return None;
                    }

                    let (s, e) = sel.ordered();

                    if i < s.entry_index || i > e.entry_index {
                        return None;
                    }

                    let sb = if i == s.entry_index { s.byte_offset } else { 0 };
                    let eb = if i == e.entry_index { e.byte_offset } else { usize::MAX };

                    Some((sb, eb))
                });

                let mut x = rect.x + pad_left;
                let mut cumulative_bytes = 0_usize;

                for span in &line.spans {
                    let mut color = span.style.fg.unwrap_or(level_color);

                    // Bold changes the resolved color, not the font variant.
                    if span.style.bold {
                        color = color.lighten(0.2);
                    }

                    // Dim attenuates the resolved foreground alpha.
                    if span.style.dim {
                        color = color.with_alpha(color.a * 0.5);
                    }

                    let run = {
                        let mut sc = self.shape_cache.borrow_mut();
                        cached_shape(&mut sc, shape_gen, cx.text_engine, &span.text, font)
                    };
                    let span_width = run.width;
                    let span_byte_start = cumulative_bytes;
                    let span_byte_end = cumulative_bytes + span.text.len();

                    if let Some(bg) = span.style.bg {
                        cx.scene.push_rect(RectF::new(x, y, span_width, row_h), bg, LAYER_CONTENT, None);
                    }

                    let mut backgrounds = Vec::new();
                    if let Some((sel_start, sel_end)) = sel_range {
                        if sel_end > span_byte_start && sel_start < span_byte_end {
                            let os = sel_start.max(span_byte_start) - span_byte_start;
                            let oe = sel_end.min(span_byte_end) - span_byte_start;
                            let x0 = x_for_offset(&run, os);
                            let x1 = x_for_offset(&run, oe);

                            if (x1 - x0) > 0.01 {
                                backgrounds.push(TextBackgroundSpan {
                                    x_offset: x0,
                                    y_offset: -(text_y_offset),
                                    width:    x1 - x0,
                                    height:   row_h,
                                    color:    sel_color,
                                });
                            }
                        }
                    }

                    if backgrounds.is_empty() {
                        cx.text_engine.draw(&run, x, y + text_y_offset, color, CONSOLE_TEXT_LAYER, cx.scene);
                    } else {
                        cx.text_engine
                            .draw_with_backgrounds(&run, x, y + text_y_offset, color, backgrounds, CONSOLE_TEXT_LAYER, cx.scene);
                    }

                    x += span_width;
                    cumulative_bytes = span_byte_end;
                }

                let entry_width = x - rect.x;

                if entry_width > tracked_max_w {
                    tracked_max_w = entry_width;
                }
            }
        }

        drop(state);

        let mut state = self.state.borrow_mut();
        if tracked_max_w > state.max_content_width {
            state.max_content_width = tracked_max_w;
        }
    }

    /// Copies a changed settled vertical offset and recomputes the visible range.
    ///
    /// Differences below the existing threshold return `false`; an applied change returns
    /// `true` for the framework's scroll synchronization invalidation.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut state = self.state.borrow_mut();
        if (state.scroll_y - scroll_y).abs() < 0.001 {
            return false;
        }

        state.scroll_y = scroll_y;
        state.compute_visible_range();

        true
    }

    /// Consumes the paint-measurement pending flag and requests the following Layout.
    fn update(&mut self, _dt: f32, cx: &mut UpdateContext) {
        if self.height_layout_pending.replace(false) {
            cx.invalidate_layout();
        }
    }

    /// Reports whether measured wrap heights have a pending Layout request.
    fn needs_update(&self) -> bool {
        self.height_layout_pending.get()
    }

    /// Selects Paint invalidation when scroll synchronization changes the visible range.
    fn scroll_sync_invalidation(&self) -> ScrollSyncInvalidation {
        ScrollSyncInvalidation::Paint
    }

    /// Returns this body's stable internal widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Excludes the body itself from hit testing; the container handles console input.
    fn hit_testable(&self) -> bool {
        false
    }

    /// Returns `ConsoleBody` for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ConsoleBody"
    }
}

impl WidgetDowncast for ConsoleBody {
    /// Borrows the concrete body for checked immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Borrows the concrete body for checked mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod text_z_order_tests {
    use super::*;
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            icon::IconRegistry,
            scene::{RectNode, SceneNode, TextNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };

    fn collect<'a>(nodes: &'a [SceneNode], texts: &mut Vec<&'a TextNode>, rects: &mut Vec<&'a RectNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => texts.push(text),
                SceneNode::Rect(rect) => rects.push(rect),
                SceneNode::RetainedFragment(fragment) => collect(&fragment.children, texts, rects),
                SceneNode::Clip(clip) => collect(&clip.children, texts, rects),
                SceneNode::Layer(layer) => collect(&layer.children, texts, rects),
                SceneNode::Scroll(scroll) => collect(&scroll.children, texts, rects),
                _ => {}
            }
        }
    }

    fn mount_console(console: Console) -> (WidgetTree, NodeId) {
        let body = console.create_body();

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(console), None, 0);
        let scroll_area = tree.add_child(root, Box::new(ScrollArea::new_unwired().with_scrollbars(false)), None, 0);
        let body = tree.add_child(scroll_area, Box::new(body), None, 0);
        tree.node_mut(scroll_area)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        tree.node_mut(root)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<Console>()
            .unwrap()
            .set_scroll_area(scroll_area);

        (tree, root)
    }

    #[test]
    fn text_selection_palette_console_paints_both_overflow_modes() {
        use crate::tests::_support::{assert_painted_text_backgrounds, text_selection_palette_cases};

        let content = "console";
        for overflow in [ConsoleOverflowMode::HorizontalScroll, ConsoleOverflowMode::Wrap] {
            for (theme, expected) in text_selection_palette_cases() {
                let console = Console::with_config(ConsoleConfig {
                    policy: ConsolePolicy::Selectable,
                    overflow,
                    ..ConsoleConfig::default()
                });
                console.push_text(content, None);
                console.state.borrow_mut().text_selection = Some(ConsoleTextSelection {
                    anchor: ConsoleTextPosition {
                        entry_index: 0,
                        byte_offset: 0,
                    },
                    head:   ConsoleTextPosition {
                        entry_index: 0,
                        byte_offset: content.len(),
                    },
                });
                let (mut tree, root) = mount_console(console);
                let frame = RetainedSceneTestHarness::new().frame(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(320.0, 120.0)),
                    &theme,
                    &mut FontManagerTextEngine::new(),
                    &IconRegistry::new(&[]),
                );
                assert_painted_text_backgrounds(&frame.scene_root, content, &[expected]);
            }
        }
    }

    #[test]
    fn explicit_text_z_console_text_is_above_owner_background() {
        let console = Console::new();
        console.push_text("visible console text", None);
        let (mut tree, root) = mount_console(console);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text_engine = FontManagerTextEngine::new();
        let frame = harness.frame(&mut tree, root, Constraints::tight(Size::new(320.0, 120.0)), &Theme::default(), &mut text_engine, &IconRegistry::new(&[]));

        let mut texts = Vec::new();
        let mut rects = Vec::new();
        collect(&frame.scene_root, &mut texts, &mut rects);
        let text = texts
            .iter()
            .find(|text| text.text == "visible console text")
            .expect("console body must paint its line");
        assert_eq!(text.z_index, CONSOLE_TEXT_LAYER);
        assert!(rects.iter().any(|rect| rect.z_index == 0));
        assert!(rects.iter().all(|rect| rect.z_index < text.z_index));
    }
}
