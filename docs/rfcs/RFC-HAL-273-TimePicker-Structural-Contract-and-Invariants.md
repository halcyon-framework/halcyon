# RFC-HAL-273: **TimePicker — Structural Contract and Invariants**

### *Time-of-Day Column Selection Widget*

**Author:** Daedalus
**Status:** Implemented (Revision 2)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)
* RFC-PM-006 (Rendering Pre-Flight Checklist)

**Amended by:** RFC-HAL-273A (TimePicker Direction Amendment)

---

# 1. Purpose

Define the structural contract and invariants for a time-of-day column picker widget. The TimePicker is a **standalone embeddable component** — a monolithic widget that renders hour, minute, optional second, and optional AM/PM columns directly.

The TimePicker is the touch/visual selection component. For fast keyboard-first desktop time entry, see RFC-HAL-273A (TimeInputField — smart masked text field).

---

# 2. Value Type

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeValue {
    pub hour: u8,
    pub minute: u8,
    pub second: Option<u8>,
}
```

### Invariants

**INV-273-V1: Hour Range**
`hour` MUST be in `0..24`. Values outside this range are clamped at construction.

**INV-273-V2: Minute Range**
`minute` MUST be in `0..60`. Values outside this range are clamped at construction.

**INV-273-V3: Second Range**
If present, `second` MUST be in `0..60`. Values outside this range are clamped at construction.

**INV-273-V4: Immutable Value Semantics**
`TimeValue` is `Copy + Clone + PartialEq + Eq`. No interior mutability.

---

# 3. Display Mode

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeDisplayMode {
    #[default]
    H24,
    H12,
}
```

**INV-273-D1: Display Mode Is Construction-Time**
Display mode is set at construction via builder. It does NOT change at runtime and does NOT affect the stored `TimeValue` — the value is always 24h internally. Display mode only affects rendering.

**INV-273-D2: AM/PM Column**
When `H12` mode is active, the widget renders an AM/PM column. The indicator is derived from `hour`: AM if `hour < 12`, PM otherwise. Toggling AM/PM flips the hour by ±12.

---

# 4. Column Model

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeColumn {
    Hour,
    Minute,
    Second,
    AmPm,
}
```

**INV-273-COL1: Column Presence**

| Column | Present When |
|--------|-------------|
| Hour | Always |
| Minute | Always |
| Second | `show_seconds == true` |
| AmPm | `display_mode == H12` |

**INV-273-COL2: Column Order**
Left to right: Hour → Minute → Second (if present) → AmPm (if present).

**INV-273-COL3: Column Sequence**
The widget maintains an ordered list of active columns based on configuration. All navigation and auto-advance operations use this sequence. The sequence is fixed at construction.

---

# 5. Widget Architecture

```rust
pub struct TimePicker {
    value: TimeValue,
    working: TimeValue,
    display_mode: TimeDisplayMode,
    show_seconds: bool,
    focused_column: TimeColumn,
    focused: bool,
    embedded: bool,
    on_commit: Option<Box<dyn FnMut(TimeValue)>>,
    digit_buffer: Option<u8>,
}
```

### Builders

```rust
TimePicker::new(TimeValue::new(14, 30, None))
    .with_display_mode(TimeDisplayMode::H12)
    .with_seconds(true)
    .on_commit(|v| { ... })
```

---

# 6. Focus and Capture Invariants

**INV-273-F1: Click Captures**
Clicking anywhere on the TimePicker gives it focus AND sets `focused_column` to whichever column was clicked (determined by pointer X position against column geometry).

**INV-273-F2: Tab Entry**
Tab from another widget enters the TimePicker with focus on the Hour column (leftmost). Shift+Tab enters on the rightmost active column.

**INV-273-F3: Internal Navigation**
While focused, Left/Right moves between columns. Tab/Shift+Tab also moves between columns.

**INV-273-F4: Tab Exit**
Tab from the last active column exits the widget (yields focus to next widget in tab order). Shift+Tab from the first column (Hour) exits backward. The widget does NOT consume Tab when it would move past the last/first column.

**INV-273-F5: Focus Visual**
When focused, the active column renders a highlight background. Unfocused: no highlight.

---

# 7. Digit Entry Invariants

**INV-273-D1: Overwrite Mode**
When the user starts typing into a column, the first digit replaces the existing value. The column shows the digit being entered, not the old value.

**INV-273-D2: Two-Digit Completion**
Each column accepts up to two digits. After two valid digits, the column value is set and focus auto-advances to the next column in sequence (INV-273-COL2).

**INV-273-D3: Sequential Flow**
Typing digits flows through columns left-to-right via auto-advance. From Hour column: type `1` `4` → hour=14, auto-advance to Minute → type `3` `0` → minute=30, auto-advance to Second (if visible) or AmPm (if H12) or stop. This means typing `1430` from the Hour column sets 14:30 naturally without manual navigation.

**INV-273-D4: Validation Per Column**
- Hour: rejects values ≥ 24 (H24) or ≥ 13 (H12)
- Minute: rejects values ≥ 60
- Second: rejects values ≥ 60
- AmPm: not digit-editable (toggle only)

If the second digit makes an invalid value, the second digit is rejected (ignored). The buffer stays at the first digit.

**INV-273-D5: Single Digit Flush**
If one digit is in the buffer and the user performs a non-digit action (presses a non-digit key, clicks elsewhere, presses Left/Right/Up/Down/Enter/Escape, or focus leaves the widget), the single digit is applied as the value (e.g., `9` → 09). No auto-advance on single digit — auto-advance only triggers on two-digit completion.

**INV-273-D6: Digit Buffer Scope**
The digit buffer is per-widget, not per-column. Switching columns (click, Left/Right, Tab) flushes the buffer first, applying any pending single digit.

---

# 8. Value Adjustment Invariants

**INV-273-A1: Up/Down Wrapping**
Up increments, Down decrements the focused column:
- Hour: wraps 23→0 (Up at 23) and 0→23 (Down at 0)
- Minute: wraps 59→0 and 0→59
- Second: wraps 59→0 and 0→59
- AmPm: toggles (flips hour by ±12)

**INV-273-A2: Scroll Wheel**
Scroll wheel adjusts the column **under the cursor**, not the focused column. This allows scroll-adjusting minutes while the keyboard focus is on hours. The focused column does not change during scroll.

**INV-273-A3: Adjustment Flushes Buffer**
Up/Down/Scroll flushes the digit buffer before applying the adjustment.

---

# 9. Commit Invariants

**INV-273-C1: Working Value**
All adjustments (digit entry, Up/Down, scroll) modify `working` only. The committed `value` is unchanged until explicit commit.

**INV-273-C2: Explicit Commit**
Enter commits `working` → `value` and fires the `on_commit` callback. No other action commits.

**INV-273-C3: Escape Resets**
Escape reverts `working` to `value` (discards all uncommitted changes) and clears the digit buffer.

**INV-273-C4: No Auto-Commit**
No auto-commit on blur, scroll, focus loss, column change, or any action other than Enter. Per RFC-HAL-002 §4.11.

---

# 10. Seconds Column

**INV-273-S1: Optional**
`show_seconds: bool` (default false). Builder: `.with_seconds(true)`.

**INV-273-S2: TimeValue Extension**
When seconds are enabled, `TimeValue.second` is `Some(u8)`. When disabled, it is `None`. The picker only displays and edits seconds when `show_seconds == true`.

**INV-273-S3: Same Rules**
The seconds column follows all digit entry, wrapping, and scroll-wheel rules identical to the minute column. Range: 0..60.

**INV-273-S4: Format**
24h with seconds: `14:30:45`. 12h with seconds: `2:30:45 PM`.

**INV-273-S5: Layout**
When seconds are visible, total width adds `separator_width + column_width` for the second colon and seconds column.

---

# 11. Layout

All geometry values from theme:

```rust
pub struct TimePickerGeometry {
    pub column_width: f32,
    pub column_height: f32,
    pub ampm_width: f32,
    pub separator_width: f32,
    pub radius: f32,
    pub field_height: f32,
    pub field_padding_x: f32,
    pub popup_padding: f32,
}
```

| Density | column_width | column_height | ampm_width | separator_width |
|---------|-------------|--------------|-----------|----------------|
| Compact | 36.0 | 28.0 | 32.0 | 12.0 |
| Regular | 42.0 | 32.0 | 36.0 | 14.0 |
| Comfortable | 48.0 | 36.0 | 40.0 | 16.0 |

**INV-273-L1: Total Width**
`column_width × num_value_columns + separator_width × num_separators + (ampm_width if H12)`

Where:
- `num_value_columns` = 2 (H:M) or 3 (H:M:S)
- `num_separators` = 1 (H:M) or 2 (H:M:S)

---

# 12. Rendering

**INV-273-R1: Pipeline Safety (RFC-PM-006)**
Standalone mode: `push_rect` / `push_border_rect` only. No rounded rects.
Embedded mode: `TextBackgroundSpan` + `push_text_with_backgrounds` only (overlay pass has no text section).

**INV-273-R2: Column Highlight**
The focused column renders a `surfaces.level2` background behind the text when the widget has focus.

**INV-273-R3: Separator**
A colon (`:`) separator renders between each pair of value columns, centered in the separator zone. Static text, not interactive, not a column.

**INV-273-R4: Text Centering**
All column text uses `compute_control_text_baseline_y` for vertical centering and horizontal centering within column width.

---

# 13. Acceptance Criteria

- `TimeValue` round-trips through the picker without loss
- 12h and 24h display modes produce correct visual output
- Optional seconds column works when enabled
- Click on any column focuses that column
- Tab enters at Hour, Shift+Tab enters at last column
- Tab from last column exits widget, Shift+Tab from Hour exits backward
- Up/Down adjusts focused column with wrapping
- Scroll wheel adjusts column under cursor (not focused column)
- Typing `1430` from Hour sets 14:30 via sequential auto-advance
- Two-digit completion validates per column
- Single digit flush applies on any non-digit action
- Enter commits, Escape resets, no auto-commit on blur

---

# 14. Non-Goals

- Date+time combined picker (see RFC-HAL-273A §4)
- Smart masked text input field (see RFC-HAL-273A §3 — TimeInputField)
- Scroll/gesture momentum for mobile (future touch RFC)
- Timezone selection
- Duration picker (different value type)

---

# 15. Removed Components

**TimePickerField** — removed. The popup-triggered field was the wrong UX pattern for desktop. Time entry on desktop should be a masked text field (RFC-HAL-273A TimeInputField). The standalone TimePicker remains for embedding and future mobile use.
