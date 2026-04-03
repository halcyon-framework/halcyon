# RFC-HAL-305: **Console Widget**

### *High-Throughput Colored Log Display with Rich Span Styling*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002 (Constitution)

---

# 1. Purpose

A scrolling log console for real-time styled text output.
Append-only, ring-buffered, high-throughput. Each line is a
sequence of colored/styled spans.

Used for: application logs, trade execution logs, system
diagnostics, strategy output, debug consoles.

**This widget does NOT depend on RFC-HAL-160** (Text Log
Substrate). RFC-160 defines aspirational substrate architecture.
The Console widget uses a concrete `VecDeque<ConsoleLine>` ring
buffer. If RFC-160 materializes later, the Console can adopt
its storage layer without changing its public API.

---

# 2. Architecture

`Console (container) + ScrollArea(ConsoleBody)`. Same pattern
as OrderBook. Shared state via `Rc<RefCell<ConsoleState>>`.

ConsoleState owns a `VecDeque<ConsoleLine>` with configurable
capacity. Oldest lines evict when full.

---

# 3. Text Model

```rust
pub struct ConsoleLine {
    /// Styled text spans.
    pub spans: Vec<ConsoleSpan>,
    /// Optional timestamp (epoch millis). Consumer provides.
    pub timestamp: Option<i64>,
    /// Optional log level. Consumer provides.
    pub level: Option<LogLevel>,
}

pub struct ConsoleSpan {
    /// Text content.
    pub text: String,
    /// Visual style.
    pub style: ConsoleStyle,
}

#[derive(Clone, Default)]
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
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}
```

---

# 4. ANSI Support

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

# 5. Consumer API

```rust
// Construction
let console = Console::new()
    .with_capacity(10_000);

// Direct push
console.push_line(line);
console.push_ansi(raw_string); // convenience: parse_ansi + push_line
console.clear();

// Channel-based (for cross-thread)
let (console, tx) = Console::new()
    .with_capacity(10_000)
    .with_update_channel();

tx.send(ConsoleUpdate::Line(line));
tx.send(ConsoleUpdate::Ansi(raw));
tx.send(ConsoleUpdate::Clear);

// Consumer polling
let events = console.take_events();
```

---

# 6. Rendering

## 6.1 ConsoleBody Paint

Fixed row height from config (similar to OrderBook). Each row
paints its spans left-to-right:

```
For each visible line:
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

## 6.2 Level Coloring

If `line.level` is set and no span has explicit fg color, the
entire line gets a level-default color:

| Level | Default Color |
|-------|--------------|
| Trace | theme muted |
| Debug | theme secondary |
| Info | theme primary |
| Warn | `0xF39C12` (amber) |
| Error | `0xE74C3C` (red) |

Consumer-set span colors override level defaults.

## 6.3 Timestamp Column

If any line has a timestamp, render a fixed-width timestamp
column on the left (dimmed, right-aligned). Format configurable
via `ConsoleConfig::timestamp_formatter`.

---

# 7. Scroll Behavior

Auto-scroll to bottom (newest). Manual scroll pauses auto-follow.
Space or End re-enables. Same pattern as OrderBook.

ScrollArea handles the mechanics. ConsoleBody reports content
height = `line_count * row_height`. Console container manages
the `pending_center` flag for re-centering.

---

# 8. Policy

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

Default: `Selectable`.

Text selection and search are complex subsystems. They are
gated by policy and implemented in later phases.

---

# 9. Interaction (Phase-Gated)

**OutputOnly:** No interaction beyond scroll.

**Selectable:** Click + drag selects text ranges. Selection
uses line index + character offset pairs (not references —
INV-305-3). Ctrl+C copies selection to clipboard.

**Interactive (future):** Ctrl+F opens inline search bar.
Matches highlighted. Up/Down jump between matches. This is
Phase 4+ work.

---

# 10. Invariants

**INV-305-0:** Bounded memory. Ring buffer capacity enforced.
Oldest lines evict when full.
**INV-305-1:** ANSI parsing is stateless per line. No cross-line
SGR state.
**INV-305-2:** Auto-scroll disabled by manual scroll. Re-enabled
by Space/End.
**INV-305-3:** Text selection uses indices (line index + char
offset), not references (RFC-HAL-002 §3.9).
**INV-305-4:** Span styles are resolved at paint time. No
pre-rendered text stored.

---

# 11. Forbidden Behaviors

**FORBID-305-0:** Console must NOT own unbounded storage. Ring
buffer only.
**FORBID-305-1:** Console must NOT parse ANSI internally. ANSI
parsing is a utility function. The widget accepts `ConsoleLine`
spans.
**FORBID-305-2:** Console must NOT create offscreen textures or
GPU pipelines. Renders into the scene graph via text engine.
**FORBID-305-3:** Console must NOT perform search/filter in
OutputOnly or Selectable policy modes.

---

# 12. Acceptance Criteria

1. Appends lines to ring buffer
2. Evicts oldest lines when capacity reached
3. Renders styled spans with correct fg/bg colors
4. Bold, italic, dim, underline render correctly
5. Level-default colors applied when no explicit span color
6. Auto-scroll to bottom on new lines
7. Manual scroll pauses auto-scroll
8. Space/End re-enables auto-scroll
9. Channel-based updates from background thread
10. Timestamp column when timestamps present
11. `parse_ansi` correctly handles 16/256/24-bit color codes
12. Text selection works in Selectable mode
13. Ctrl+C copies selection

---

# 13. Implementation Phases

**Phase 1:** OutputOnly mode. Console + ScrollArea + ConsoleBody.
VecDeque ring buffer. Monochrome text (no span styling yet).
Push line, auto-scroll. Demo with simulated log output.

**Phase 2:** Styled spans. Fg/bg color, bold, dim. Level-default
colors. Timestamp column.

**Phase 3:** ANSI utility. `parse_ansi` function. Convenience
`push_ansi` method. Demo with colored log output.

**Phase 4:** Selectable mode. Text selection via click+drag.
Ctrl+C clipboard copy.

**Phase 5 (future):** Interactive mode. Ctrl+F search. Match
highlighting. Level filter.

---

# 14. Consistency Matrix (RFC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Widget in tree. |
| B — Phase Separation | Preserved. Channel drained in update(), paint is pure. |
| C — ID-based Identity | Preserved. WidgetId. |
| D — Pure Data | Preserved. ConsoleLine is pure data. |
| E — GPU-First | N/A — text engine rendering. |
| F — Sovereignty | Preserved. No OS interaction. |
