# RFC-HAL-305: **Console Widget**

### *High-Throughput Colored Log Display with ANSI and Custom Styling*

**Author:** JC
**Status:** Draft
**Depends on:** RFC-HAL-002, RFC-HAL-160 (Text Log Substrate)

---

# 1. Purpose

A professional log console for real-time output display.
Supports colored text via ANSI escape sequences or a custom
rich-span API. Append-only, ring-buffered, high-throughput.

Used for: application logs, trade execution logs, system
diagnostics, strategy output, debug consoles.

# 2. Architecture

Builds on RFC-HAL-160 (Text Log Substrate) for the data layer.
Widget layer: `Console (container) + ScrollArea(ConsoleBody)`.

Ring buffer with configurable capacity (default: 10,000 lines).
Oldest lines evict when full.

# 3. Text Model

Each line is a sequence of styled spans:

```rust
pub struct ConsoleLine {
    pub spans: Vec<ConsoleSpan>,
    pub timestamp: Option<i64>,
    pub level: Option<LogLevel>,
}

pub struct ConsoleSpan {
    pub text: String,
    pub style: ConsoleStyle,
}

pub struct ConsoleStyle {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub dim: bool,
    pub underline: bool,
}

pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}
```

# 4. ANSI Support

The widget accepts raw strings with ANSI escape sequences
and parses them into ConsoleSpan sequences. Standard 16-color,
256-color, and 24-bit ANSI codes supported.

```rust
console.push_ansi("\x1b[31mERROR\x1b[0m: connection failed");
// Parsed to: [("ERROR", red), (": connection failed", default)]
```

Also accepts pre-parsed spans directly:

```rust
console.push_line(ConsoleLine {
    spans: vec![
        ConsoleSpan { text: "ERROR".into(), style: ConsoleStyle { fg: Some(Color::from_hex(0xFF0000)), bold: true, ..Default::default() }},
        ConsoleSpan { text: ": connection failed".into(), style: ConsoleStyle::default() },
    ],
    ..Default::default()
});
```

# 5. Consumer API

```rust
let (console, tx) = Console::new()
    .with_capacity(10_000)
    .with_update_channel();

// Data thread:
tx.send(ConsoleUpdate::Line(ConsoleLine { ... }));
tx.send(ConsoleUpdate::Ansi(String::from("...")));
tx.send(ConsoleUpdate::Clear);
```

# 6. Interaction

- Auto-scroll to bottom (newest). Manual scroll pauses.
  Space or End re-enables.
- Text selection (multi-line, copy to clipboard).
- Ctrl+F search/filter (highlight matches, jump between).
- Right-click context menu: Copy, Clear, Filter by level.
- Optional level filter buttons (TRACE/DEBUG/INFO/WARN/ERROR).

# 7. Invariants

**INV-305-0:** Bounded memory via ring buffer.
**INV-305-1:** ANSI parsing is stateless per line (no cross-line state).
**INV-305-2:** Auto-scroll disabled by manual scroll, re-enabled by Space/End.
**INV-305-3:** Text selection uses indices, not references (RFC-HAL-002 §3.9).
