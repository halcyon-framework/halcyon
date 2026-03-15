# RFC-HAL-273: **TimePicker — Structural Contract and Invariants**

### *Time-of-Day Selection Widget*

**Author:** Daedalus
**Status:** Implemented
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)
* RFC-HAL-238 (DatePicker — Structural Contract and Invariants)
* RFC-HAL-199 (Popup, ComboBox, and Anchored Selection Controls)

---

# 1. Purpose

Define the structural contract and invariants for a time-of-day picker widget and its companion field trigger.

This RFC follows the same architectural pattern as RFC-HAL-238 (DatePicker): a core picker widget containing the selection UI, and a field widget that presents a compact display and opens the picker in a popup overlay.

---

# 2. Value Type

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeValue {
    pub hour: u8,   // 0..24
    pub minute: u8, // 0..60
}
```

No seconds column — hours and minutes only for MVP.

### Invariants

**INV-273-V1: Hour Range**
`hour` MUST be in `0..24`. Values outside this range are clamped at construction.

**INV-273-V2: Minute Range**
`minute` MUST be in `0..60`. Values outside this range are clamped at construction.

**INV-273-V3: Immutable Value Semantics**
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
When `H12` mode is active, the widget renders a third column showing "AM" or "PM". The indicator is derived from `hour`: AM if `hour < 12`, PM otherwise. Toggling AM/PM flips the hour by 12.

---

# 4. Widget Architecture

## TimePicker (Monolithic Widget)

The TimePicker is a **monolithic widget** — no child composition. It renders all columns directly in `paint()`, following the same pattern as SegmentedControl.

```rust
pub struct TimePicker {
    value: TimeValue,        // committed
    working: TimeValue,      // uncommitted, modified by interaction
    display_mode: TimeDisplayMode,
    focused_column: TimeColumn,  // Hour | Minute | AmPm
    focused: bool,
    embedded: bool,          // true when inside popup
    on_commit: Option<Box<dyn FnMut(TimeValue)>>,
    digit_buffer: Option<u8>,
}
```

## TimePickerField (Popup Trigger)

Follows ColorPickerField/DatePickerField overlay pattern exactly:
- Compact trigger displaying formatted time text
- Click/Enter opens TimePicker in a popup overlay
- Backdrop click or Escape closes popup and resets working value
- Enter inside picker commits and closes popup

---

# 5. Interaction Invariants

**INV-273-I1: Column Navigation**
Left/Right arrow keys move between columns. Tab advances, Shift+Tab reverses. Wrapping: Hour ↔ Minute (H24), Hour → Minute → AmPm → Hour (H12).

**INV-273-I2: Value Adjustment**
Up/Down arrow keys increment/decrement the focused column by 1. Hour wraps 23→0 and 0→23. Minute wraps 59→0 and 0→59. AmPm toggles (flips hour by 12).

**INV-273-I3: Scroll Wheel**
Scroll wheel on a column increments/decrements based on the column under the cursor. Same wrapping rules as Up/Down.

**INV-273-I4: Explicit Commit Only**
Per RFC-HAL-002 §4.11 and RFC-HAL-136: the working value becomes the committed value only on explicit Enter key. No auto-commit on blur, scroll, or focus loss.

**INV-273-I5: Direct Digit Entry**
Typing a digit into a focused column stores it in a buffer. Second digit completes entry: `buffer * 10 + digit`. If valid (hour < 24, minute < 60), applies and advances to next column. If invalid, second digit is ignored. Non-digit input flushes the single-digit buffer.

**INV-273-I6: Escape Resets**
Escape resets working value to committed value and clears digit buffer.

---

# 6. TimePickerField

A compact trigger widget displaying the current `TimeValue` as formatted text (e.g., "14:30" or "9:15 AM"). On activation (click or Enter), opens the `TimePicker` in a popup overlay.

**INV-273-F1: Format String**
The field renders `TimeValue` using `format_24h()` or `format_12h()` based on display mode.

**INV-273-F2: Popup Lifecycle**
Follows ColorPickerField/DatePickerField overlay pattern:
- Full-window backdrop for click-away dismissal
- Popup background blocker (TextBackgroundSpan at LAYER_OVERLAY + 1)
- Popup border at LAYER_OVERLAY
- Coordinate translation for pointer events into popup
- Escape closes without commit, Enter commits and closes

**INV-273-F3: No Clock Icon**
No clock icon in MVP (no clock icon in registry). Field shows text only.

---

# 7. Layout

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

| Density | column_width | column_height | ampm_width | separator_width | radius | field_height | field_padding_x | popup_padding |
|---------|-------------|--------------|-----------|----------------|--------|-------------|----------------|--------------|
| Compact | 36.0 | 28.0 | 32.0 | 12.0 | 2.0 | 24.0 | 6.0 | 6.0 |
| Regular | 42.0 | 32.0 | 36.0 | 14.0 | 2.0 | 28.0 | 8.0 | 8.0 |
| Comfortable | 48.0 | 36.0 | 40.0 | 16.0 | 3.0 | 32.0 | 10.0 | 10.0 |

**INV-273-L1: Fixed Column Width**
Each time column has a fixed width from the theme. Total width = `column_width × 2 + separator_width + (ampm_width if H12)`.

---

# 8. Rendering

**INV-273-R1: Pipeline Safety**
TimePicker uses `push_rect` / `push_border_rect` only (no rounded rects). All same pipeline. Learned from RFC-278 pipeline segregation work.

**INV-273-R2: Column Highlight**
The focused column renders a `surfaces.level2` background rect at LAYER_CONTENT + 1 when the widget has focus.

**INV-273-R3: Separator**
A colon (`:`) separator renders between hour and minute columns, centered in the separator zone. Static text, not interactive.

**INV-273-R4: Text Centering**
All column text uses `compute_control_text_baseline_y` for vertical centering and horizontal centering within column width.

---

# 9. Acceptance Criteria

- `TimeValue` round-trips through the picker without loss
- 12h and 24h display modes produce correct visual output
- Commit requires explicit Enter — no auto-commit
- Column navigation works via keyboard (arrows, Tab) and pointer (click)
- Scroll wheel adjusts the column under cursor
- Direct digit entry works with two-digit completion
- TimePickerField opens popup, propagates committed value back
- Escape closes popup without committing
- Pipeline-safe rendering (push_rect only)

---

# 10. Non-Goals

- Seconds column (future extension)
- Date+time combined picker (compose DatePicker + TimePicker externally)
- Timezone selection
- Duration picker (different value type, different RFC)
- Clock icon on trigger field
- Localized time format strings beyond 12h/24h
