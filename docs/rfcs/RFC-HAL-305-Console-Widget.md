# RFC-HAL-305: **Console Widget**

### *High-Throughput Colored Log Display with Rich Span Styling*

**Author:** Daedalus
**Status:** Draft
**Depends on:** RFC-HAL-002 (Constitution)

---

# 1. Purpose

A scrolling log console for real-time styled text output.
Append-only, ring-buffered, high-throughput. Each line is a
sequence of colored/styled spans.

Used for: application logs, system diagnostics, debug consoles,
strategy output, any streaming text output.

**This widget does NOT depend on RFC-HAL-160** (Text Log
Substrate). RFC-160 defines aspirational substrate architecture.
The Console widget uses a concrete `SlidingWindow<ConsoleLine>`
ring buffer (`crate::core::sliding_window::SlidingWindow`).
If RFC-160 materializes later, the Console can adopt its storage
layer without changing its public API.

---

# 2. Architecture

`Console (container) + ScrollArea(ConsoleBody)`. Same pattern
as OrderBook (RFC-HAL-303). Shared state via
`Rc<RefCell<ConsoleState>>`.

ConsoleState owns a `SlidingWindow<ConsoleLine>` with fixed
capacity. SlidingWindow auto-evicts the oldest entry on push
when full — no manual capacity checks needed.

Tree structure:

```
Console (container, owns state)
└─ ScrollArea (new_unwired + wire_content)
   └─ ConsoleBody (inner paint widget, shares state via Rc)
```

---

# 3. Text Model

```rust
#[derive(Clone, Debug)]
pub struct ConsoleLine {
    /// Styled text spans.
    pub spans: Vec<ConsoleSpan>,
    /// Optional timestamp (epoch millis). Consumer provides.
    pub timestamp: Option<i64>,
    /// Optional log level. Consumer provides.
    pub level: Option<ConsoleLevel>,
}

#[derive(Clone, Debug)]
pub struct ConsoleSpan {
    /// Text content.
    pub text: String,
    /// Visual style.
    pub style: ConsoleStyle,
}

#[derive(Clone, Debug, Default)]
pub struct ConsoleStyle {
    /// Foreground color. None = theme primary text.
    pub fg: Option<Color>,
    /// Background color. None = transparent.
    pub bg: Option<Color>,
    /// Bold text.
    pub bold: bool,
    /// Italic text.
    pub italic: bool,
    /// Dimmed (reduced opacity).
    pub dim: bool,
    /// Underline.
    pub underline: bool,
}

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
            ConsoleLevel::Info  => "INFO",
            ConsoleLevel::Warn  => "WARN",
            ConsoleLevel::Error => "ERROR",
        }
    }
}
```

**Note:** The enum is `ConsoleLevel`, not `LogLevel`. `LogLevel`
collides with `tracing::Level`, `log::Level`, and consumer-defined
level enums. `ConsoleLevel` is widget-scoped and unambiguous.

All types derive `Clone + Debug` — required by
`SlidingWindow<T: Debug + Clone>`.

---

# 4. Configuration

```rust
pub struct ConsoleConfig {
    /// Maximum lines in ring buffer. Default: 10_000.
    /// INV-305-0: Bounded memory (enforced by SlidingWindow).
    pub capacity: usize,
    /// Row height in logical pixels. Default: 16.0.
    pub row_height: f32,
    /// Font size for console text. Default: 12.0.
    pub font_size: f32,
    /// Left padding in logical pixels. Default: 8.0.
    pub padding_left: f32,
    /// If true, widget signals needs_animation() for continuous
    /// frames. Use for live/real-time log displays. Default: true.
    pub live: bool,
    /// Timestamp column formatter. When set, lines with
    /// `timestamp: Some(ms)` render a fixed-width timestamp
    /// column on the left (dimmed, right-aligned).
    /// The formatter receives epoch millis, returns a display
    /// string. The column width is determined by measuring
    /// the formatter output for the first timestamped line.
    /// Default: None (no timestamp column).
    pub timestamp_formatter: Option<Arc<dyn Fn(i64) -> String>>,
    /// Policy governing interaction level. Default: OutputOnly.
    pub policy: ConsolePolicy,
}
```

---

# 5. ANSI Support

ANSI parsing is a **utility function**, not baked into the
widget. The widget accepts `ConsoleLine` spans. A standalone
parsing function converts raw ANSI strings to spans:

```rust
/// Parse ANSI escape sequences into ConsoleSpan sequences.
/// Stateless per call — no cross-line state.
pub fn parse_ansi(input: &str) -> Vec<ConsoleSpan> { ... }
```

Supports: SGR codes (colors, bold, italic, dim, underline,
reset). Standard 16-color, 256-color (ESC[38;5;Nm), and
24-bit (ESC[38;2;R;G;Bm).

The consumer calls `parse_ansi` and feeds the result to the
console, or constructs spans directly:

```rust
// Via ANSI utility:
console.push_line(ConsoleLine {
    spans: parse_ansi("\x1b[31mERROR\x1b[0m: connection failed"),
    ..Default::default()
});

// Via direct spans:
console.push_line(ConsoleLine {
    spans: vec![
        ConsoleSpan {
            text: "ERROR".into(),
            style: ConsoleStyle {
                fg: Some(Color::from_hex(0xFF0000)),
                bold: true,
                ..Default::default()
            },
        },
        ConsoleSpan {
            text: ": connection failed".into(),
            style: ConsoleStyle::default(),
        },
    ],
    ..Default::default()
});
```

---

# 6. Consumer API

```rust
// Construction
let console = Console::new()
    .with_capacity(10_000);

// Direct push (same-thread)
console.push_line(line);
console.push_text("message", Some(ConsoleLevel::Info));
console.push_ansi(raw_string); // convenience: parse_ansi + push_line
console.clear();

// Channel-based (for cross-thread)
let (console, tx) = Console::new()
    .with_capacity(10_000)
    .with_update_channel();

tx.send(ConsoleUpdate::Line(line));
tx.send(ConsoleUpdate::Ansi(raw));
tx.send(ConsoleUpdate::Clear);
```

---

# 7. Rendering

## 7.1 ConsoleBody Paint

Fixed row height from config. Each row paints its spans
left-to-right:

```
For each VISIBLE line (see §7.4):
  x = padding
  For each span in line.spans:
    Resolve style → font_size, color, bold/italic
    Shape + draw text at (x, y) with resolved color
    x += text_width
```

Bold: use the font's bold variant if available, otherwise
lighten the color by 20%.

Dim: multiply alpha by 0.5.

Background spans: push a rect behind the text at the span's
bg color.

## 7.2 Level Coloring

Level-default colors are resolved **at paint time** using the
current theme. This ensures correct rendering in both light and
dark modes.

If `line.level` is set and a span has `fg: None`, the span
inherits the level-default color:

| Level | Default Color |
|-------|--------------|
| Trace | `cx.theme.colors.typography.muted` |
| Debug | `cx.theme.colors.typography.secondary` |
| Info  | `cx.theme.colors.typography.primary` |
| Warn  | `Color::from_hex(0xF39C12)` (amber) |
| Error | `Color::from_hex(0xE74C3C)` (red) |

Consumer-set span colors (`style.fg = Some(...)`) override
level defaults.

There is NO `default_color()` method on ConsoleLevel. The
widget resolves colors at paint time with theme access. A
standalone method cannot access the theme and would produce
wrong colors in dark mode.

## 7.3 Timestamp Column

If `ConsoleConfig::timestamp_formatter` is set and a line has
`timestamp: Some(ms)`, render a fixed-width timestamp column
on the left, dimmed (`cx.theme.colors.typography.muted`),
right-aligned within the column.

Column width: measured once from the formatter output of the
first timestamped line, then cached. All subsequent timestamps
use the same column width for alignment.

## 7.4 Visible Range Culling

**INV-305-5:** ConsoleBody MUST only paint lines within the
visible viewport range. With 10,000 lines at 16px each, painting
all of them is O(n) text shaping per frame — catastrophic.

SlidingWindow provides O(1) indexed access via `get(index)`,
making range-based iteration trivial:

```
first_visible = max(0, floor(scroll_offset / row_height))
last_visible = min(line_count - 1, ceil((scroll_offset + viewport_h) / row_height))

for i in first_visible..=last_visible:
    let line = state.lines.get(i).unwrap();
    paint line at y = i * row_height
```

**Phase 1 simplification:** If determining the visible range
from paint-time coordinates is complex, paint all lines and
rely on ScrollArea clip. Add visible range culling in Phase 3
when performance matters. Mark with TODO comment.

---

# 8. Line Overflow Behavior

Lines do NOT wrap. Console is a fixed-row-height log viewer.
Each line occupies exactly one row regardless of content width.

If a line's total span width exceeds the viewport width, the
excess is clipped by the ScrollArea's horizontal clip boundary.
Horizontal scrolling is NOT enabled by default — log lines are
typically short enough to fit.

If horizontal scrolling is needed (future), it would be enabled
via `ScrollArea::enable_horizontal_scrollbar(true)`. ConsoleBody
would report `content_size.width = max(line_widths)` in layout.
This is Phase 5+ scope.

---

# 9. Scroll Behavior

Auto-scroll to bottom (newest). Manual scroll pauses auto-follow.
Space or End re-enables.

## 9.1 Auto-Scroll Mechanism

Console container owns `pending_scroll_to_bottom: bool`. When
new lines are pushed (via `push_line` or channel drain), Console
sets this flag. In layout, if the flag is set, Console reads the
ScrollArea via its stored `scroll_area_id` and calls
`scroll_to_y(content_height - viewport_height)`.

## 9.2 Manual Scroll Detection

**Problem:** ScrollArea owns wheel events. Console doesn't
receive them. How does Console know the user scrolled away
from the bottom?

**Solution:** Console checks the scroll position in `layout()`
BEFORE applying auto-scroll. If the ScrollArea's current
`visual_scroll_y()` is NOT within one `row_height` of the
maximum scroll extent, the user has manually scrolled away.
Set `manual_scroll = true`.

```rust
// In Console::layout, before auto-scroll:
if let Some(sa_id) = self.scroll_area_id {
    if let Some(node) = _cx.tree.node(sa_id) {
        if let Some(sa) = node.widget.as_any().downcast_ref::<ScrollArea>() {
            let visual_y = sa.visual_scroll_y();
            let state = self.state.borrow();
            let content_h = state.lines.len() as f32 * state.config.row_height;
            let max_scroll = (content_h - h).max(0.0);
            let at_bottom = (visual_y - max_scroll).abs() < state.config.row_height;
            if !at_bottom {
                self.manual_scroll = true;
            }
        }
    }
}
```

When `manual_scroll` is true, `pending_scroll_to_bottom` is
ignored — new lines append but the view doesn't jump.

Space or End key resets `manual_scroll = false` and sets
`pending_scroll_to_bottom = true`.

`manual_scroll` lives on the Console struct (container-level
concern), NOT on ConsoleState (shared state). ConsoleBody does
not need scroll awareness.

---

# 10. Policy

```rust
pub enum ConsolePolicy {
    /// Output only. No text selection, no search.
    OutputOnly,
    /// Selectable text. Copy to clipboard via Ctrl+C.
    Selectable,
    /// Full interactive: selectable + search (Ctrl+F).
    Interactive,
}
```

Default: `OutputOnly` until Selectable mode is implemented
(Phase 4). Once Phase 4 ships, default changes to `Selectable`.

Text selection and search are complex subsystems. They are
gated by policy and implemented in later phases.

---

# 11. Interaction (Phase-Gated)

**OutputOnly:** No interaction beyond scroll. Space/End for
auto-scroll re-enable.

**Selectable:** Click + drag selects text ranges. Selection
uses line index + character offset pairs (not references —
INV-305-3). Ctrl+C copies selection to clipboard.

**Interactive (future):** Ctrl+F opens inline search bar.
Matches highlighted. Up/Down jump between matches. This is
Phase 5+ work.

---

# 12. Invariants

**INV-305-0:** Bounded memory. SlidingWindow capacity enforced.
Auto-evicts oldest on push when full.

**INV-305-1:** ANSI parsing is stateless per line. No cross-line
SGR state.

**INV-305-2:** Auto-scroll disabled by manual scroll. Re-enabled
by Space/End.

**INV-305-3:** Text selection uses indices (line index + char
offset), not references (RFC-HAL-002 §3.9).

**INV-305-4:** Span styles are resolved at paint time. No
pre-rendered text stored. Level-default colors resolved from
theme (dark mode safe).

**INV-305-5:** ConsoleBody MUST only paint lines within the
visible viewport range (visible range culling). SlidingWindow
`get(index)` provides O(1) access for range iteration. Phase 1
may defer this with a TODO comment.

**INV-305-6:** Lines do not wrap. One line = one row. Overflow
is clipped.

**INV-305-7:** `manual_scroll` lives on Console (container),
not on ConsoleState (shared state).

---

# 13. Forbidden Behaviors

**FORBID-305-0:** Console must NOT own unbounded storage.
SlidingWindow ring buffer only.

**FORBID-305-1:** Console must NOT parse ANSI internally. ANSI
parsing is a utility function. The widget accepts `ConsoleLine`
spans.

**FORBID-305-2:** Console must NOT create offscreen textures or
GPU pipelines. Renders into the scene graph via text engine.

**FORBID-305-3:** Console must NOT perform search/filter in
OutputOnly or Selectable policy modes.

**FORBID-305-4:** ConsoleLevel must NOT have a `default_color()`
method. Level colors are resolved from theme at paint time.
A standalone method cannot access the theme and produces wrong
colors in dark mode.

**FORBID-305-5:** Console must NOT use VecDeque for line storage.
SlidingWindow (`crate::core::sliding_window`) is Halcyon's ring
buffer. Using VecDeque is reinvention.

---

# 14. Acceptance Criteria

1. Appends lines to SlidingWindow ring buffer
2. Auto-evicts oldest lines when capacity reached
3. Renders styled spans with correct fg/bg colors
4. Bold, italic, dim, underline render correctly
5. Level-default colors applied when no explicit span color
6. Level colors theme-aware (dark mode correct)
7. Auto-scroll to bottom on new lines
8. Manual scroll pauses auto-scroll
9. Space/End re-enables auto-scroll
10. Channel-based updates from background thread
11. Timestamp column when timestamps and formatter present
12. `parse_ansi` correctly handles 16/256/24-bit color codes
13. Text selection works in Selectable mode
14. Ctrl+C copies selection
15. Lines do not wrap (single-row, clipped)
16. Visible range culling for large line counts

---

# 15. Implementation Phases

**Phase 1:** OutputOnly mode. Console + ScrollArea + ConsoleBody.
SlidingWindow ring buffer. Fg color per span (simplified
ConsoleStyle with fg only). Level-default colors (theme-aware).
Push line, auto-scroll. Demo with simulated log output.

**Phase 2:** Full ConsoleStyle. Bg color, bold, dim, italic,
underline. Timestamp column with formatter.

**Phase 3:** Manual scroll detection. Visible range culling.
ANSI utility (`parse_ansi`). Convenience `push_ansi` method.

**Phase 4:** Selectable mode. Text selection via click+drag.
Ctrl+C clipboard copy. Default policy changes to Selectable.

**Phase 5 (future):** Interactive mode. Ctrl+F search. Match
highlighting. Level filter. Horizontal scroll for wide lines.

---

# 16. Consistency Matrix (RFC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Widget in tree. |
| B — Phase Separation | Preserved. Channel drained in update(), paint is pure. |
| C — ID-based Identity | Preserved. WidgetId. |
| D — Pure Data | Preserved. ConsoleLine is pure data. |
| E — GPU-First | Preserved. Text engine renders into scene graph. |
| F — Sovereignty | Preserved. No OS interaction. |
