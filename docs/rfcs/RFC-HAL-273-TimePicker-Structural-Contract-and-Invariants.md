# RFC-HAL-273: **TimePicker — Structural Contract and Invariants**

### *Time-of-Day Selection Widget*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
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
pub struct TimeValue {
    pub hour: u8,
    pub minute: u8,
    pub second: Option<u8>,
}
```

### Invariants

**INV-273-V1: Hour Range**
`hour` MUST be in `0..24`. Values outside this range are rejected at construction.

**INV-273-V2: Minute Range**
`minute` MUST be in `0..60`.

**INV-273-V3: Second Range**
If present, `second` MUST be in `0..60`.

**INV-273-V4: Immutable Value Semantics**
`TimeValue` is `Copy + Clone + PartialEq + Eq`. No interior mutability.

---

# 3. Display Mode

```rust
pub enum TimeDisplayMode {
    H24,
    H12,
}
```

**INV-273-D1: Display Mode Is Read-Only at Runtime**
Display mode is set at construction or from the theme. It does NOT affect the stored `TimeValue` — the value is always 24h internally. Display mode only affects rendering.

**INV-273-D2: AM/PM Indicator**
When `H12` mode is active, the widget MUST render an AM/PM indicator. The indicator is derived from `hour`: AM if `hour < 12`, PM otherwise.

---

# 4. Widget State

```rust
pub struct TimePickerState {
    /// Current committed value.
    value: TimeValue,
    /// Working selection (uncommitted).
    working: TimeValue,
    /// Which column is focused (Hour | Minute | Second | AmPm).
    focused_column: TimeColumn,
    /// Display mode.
    display_mode: TimeDisplayMode,
    /// Whether seconds column is visible.
    show_seconds: bool,
}
```

---

# 5. Interaction Invariants

**INV-273-I1: Column Navigation**
Left/Right arrow keys move between columns (Hour → Minute → Second → AM/PM). Tab also advances. Shift+Tab reverses.

**INV-273-I2: Value Adjustment**
Up/Down arrow keys increment/decrement the focused column's value by 1. The value wraps: hour wraps 23→0 and 0→23, minute wraps 59→0 and 0→59.

**INV-273-I3: Scroll Wheel**
Scroll wheel on a column increments/decrements the same as Up/Down arrows. Same wrapping rules.

**INV-273-I4: No Auto-Commit on Scroll**
Scroll adjustments modify the working value only. Commit requires explicit action (Enter, click-confirm, or popup dismissal with confirm).

**INV-273-I5: Direct Digit Entry**
Typing a digit into a focused column replaces the column's value. Two consecutive digits complete entry and advance to the next column. Invalid sequences (e.g., hour "29") are rejected — the second digit is ignored.

**INV-273-I6: Explicit Commit Only**
Per RFC-HAL-002 §4.11 and RFC-HAL-136: the working value becomes the committed value only on explicit user action (Enter key, confirm button, or equivalent). No implicit commit on blur, focus loss, or popup dismissal without confirmation.

---

# 6. TimePickerField

A compact trigger widget displaying the current `TimeValue` as formatted text (e.g., "14:30" or "2:30 PM"). On activation (click or Enter), opens the `TimePicker` in a popup overlay per RFC-HAL-199.

**INV-273-F1: Format String**
The field renders `TimeValue` using a format derived from `TimeDisplayMode`. No user-editable text — the field is display-only with popup activation.

**INV-273-F2: Swatch/Icon**
Optional clock icon to the left of the time text, sourced from the icon registry.

**INV-273-F3: Popup Lifecycle**
Follows RFC-HAL-199 popup overlay lifecycle. Push on activate, pop on click-outside or Escape. Confirm propagates working value back through `cx.update(...)`.

---

# 7. Layout

All geometry values read from theme:

```rust
pub struct TimePickerGeometry {
    pub column_width: f32,
    pub column_height: f32,
    pub separator_width: f32,
    pub radius: f32,
    pub field_height: f32,
    pub field_padding_x: f32,
    pub popup_padding: f32,
}
```

**INV-273-L1: Fixed Column Width**
Each time column (hour, minute, second, AM/PM) has a fixed width from the theme. No dynamic sizing.

---

# 8. Rendering

**INV-273-R1: Column Highlight**
The focused column is visually highlighted (background tint or border). Unfocused columns render at default contrast.

**INV-273-R2: Separator**
A colon (`:`) separator renders between hour:minute and minute:second. The separator is a static text element, not interactive.

**INV-273-R3: Scroll Affordance**
Optional up/down arrows above and below each column to indicate scroll/adjustment capability. These are visual affordances, not required for interaction.

---

# 9. Acceptance Criteria

- `TimeValue` round-trips through the picker without loss.
- 12h and 24h display modes produce correct visual output.
- Commit requires explicit user action — no auto-commit.
- Column navigation works via keyboard (arrows, Tab) and pointer (click).
- Scroll wheel adjusts the focused column.
- Direct digit entry works with two-digit completion.
- TimePickerField opens popup, propagates committed value back.

---

# 10. Non-Goals

- Date+time combined picker (compose DatePicker + TimePicker externally).
- Timezone selection.
- Duration picker (different value type, different RFC).
- Localized time format strings beyond 12h/24h (future extension).
