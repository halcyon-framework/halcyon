# SPEC-HAL-328: Widget Focus & Capture Compliance Matrix

### *Normative Reference for Widget Keyboard Interaction*

**Author:** JC
**Status:** Active
**Depends on:** SPEC-HAL-038 (Focus), SPEC-HAL-176 (Keyboard Routing), SPEC-HAL-326 (Tree Navigation)

---

## 1. Purpose

This SPEC defines the exact keyboard interaction contract
for every focusable widget in Halcyon. It is the single
source of truth for:

- Whether a widget enters Capture mode
- What arrow keys do in Navigation vs Capture
- What I/Enter/Space/Escape do
- What visual indicators are shown in each state

Any widget behavior that contradicts this matrix is a bug.

---

## 2. Two Modes

**Navigation Mode** — Default. Focus ring visible. Arrow
keys (and H/J/K/L) move focus between widgets via tree
navigation. I/Enter activates or enters Capture.

**Capture Mode** — Widget owns the keyboard. Arrow keys
are consumed by the widget (cursor movement, value changes).
H/J/K/L type characters (text widgets) or are consumed
by the widget. Escape exits Capture and returns to
Navigation.

**Escape in Navigation Mode** — removes focus entirely. No
widget has focus, no focus ring is visible. The framework
remembers the last focused widget. The next navigation key
(Tab, arrows, HJKL) resumes focus from the remembered
widget, not from the top of the tree.

---

## 3. Widget Categories

### 3.1 Category A: Instant-Action (No Capture)

Activate on I/Enter/Space. Return to Navigation immediately.
Never enter Capture mode.

**Widgets:** Button, Checkbox, Switch

| Trait Method                    | Value  |
|---------------------------------|--------|
| `focusable()`                   | true   |
| `capture_eligible()`            | false  |
| `accepts_keyboard_activation()` | true   |

| Input              | Navigation Mode     | Capture Mode |
|---------------------|---------------------|--------------|
| Arrows / HJKL       | framework navigates | N/A          |
| I / Enter / Space    | fire action         | N/A          |
| Escape               | defocus (park)      | N/A          |

**Visual:** Focus ring in Navigation. Brief press animation
on activation. No capture indicator.

---

### 3.2 Category B: Internal-Navigation (No Capture)

Handle arrows for INTERNAL navigation (switching tabs,
selecting options) even in Navigation mode. Do NOT enter
Capture mode.

**Widgets:** SegmentedControl (TabBar), RadioGroup

| Trait Method                    | Value  |
|---------------------------------|--------|
| `focusable()`                   | true   |
| `capture_eligible()`            | false  |
| `accepts_keyboard_activation()` | true   |

| Input              | Navigation Mode            | Capture Mode |
|---------------------|----------------------------|--------------|
| Arrows / HL         | navigate within widget     | N/A          |
| I / Enter / Space    | activate focused item      | N/A          |
| Escape               | defocus (park)             | N/A          |

**Visual:** Focus ring on widget. Internal highlight on
active segment/option.

**Key property:** Arrows are consumed by the widget even
in Navigation mode. This is correct because the arrow
handling IS navigation (within the widget), not value
manipulation.

**handle_event:** Does NOT check `cx.keyboard_mode` for
arrows. Always handles them.

---

### 3.3 Category C: Value-Editing (Capture Required)

Change a numeric or spatial value via arrows. Arrows ONLY
work in Capture mode. In Navigation mode, arrows navigate
between widgets.

**Widgets:** Slider, RangeSlider, SpinBox, TimePicker

| Trait Method                    | Value  |
|---------------------------------|--------|
| `focusable()`                   | true   |
| `capture_eligible()`            | true   |
| `accepts_keyboard_activation()` | false  |

| Input              | Navigation Mode     | Capture Mode        |
|---------------------|---------------------|---------------------|
| Arrows / HJKL       | framework navigates | change value        |
| I / Enter            | enter Capture       | (commit / no-op)    |
| Escape               | defocus (park)      | exit Capture        |

**Visual:** Focus ring in Navigation. Capture indicator
(thicker/brighter border) in Capture.

**handle_event:** MUST check `cx.keyboard_mode == Capture`
before handling arrows for value changes. In Navigation
mode, return false for arrows.

---

### 3.4 Category D: Text-Input (Capture Required)

Accept typed text. Arrows move cursor. All keyboard
interaction requires Capture mode.

**Widgets:** TextField, TextArea, TagInput

| Trait Method                    | Value  |
|---------------------------------|--------|
| `focusable()`                   | true   |
| `capture_eligible()`            | true   |
| `accepts_keyboard_activation()` | false  |

| Input              | Navigation Mode     | Capture Mode        |
|---------------------|---------------------|---------------------|
| Arrows              | framework navigates | move cursor         |
| H/J/K/L              | framework navigates | type letter         |
| I / Enter            | enter Capture       | newline / commit    |
| Other keys           | (no effect)         | type character      |
| Escape               | defocus (park)      | exit Capture        |

**Visual:** Focus ring in Navigation. Capture indicator +
visible caret in Capture.

**handle_event:** MUST check `cx.keyboard_mode == Capture`
before handling keyboard input. In Navigation mode, return
false for all keys except activation.

---

### 3.5 Category E: Popup (Capture for Popup)

Open a popup/dropdown on activation. The popup is a
separate interaction context.

**Widgets:** ComboBox, DatePickerField, ColorPickerField

| Trait Method                    | Value  |
|---------------------------------|--------|
| `focusable()`                   | true   |
| `capture_eligible()`            | true   |
| `accepts_keyboard_activation()` | false  |

| Input              | Navigation Mode     | Capture (Popup Open)  |
|---------------------|---------------------|-----------------------|
| Arrows / HJKL       | framework navigates | navigate popup items  |
| I / Enter            | open popup          | select item / confirm |
| Escape               | defocus (park)      | close popup           |

**Visual:** Focus ring in Navigation. Capture indicator +
open popup in Capture.

**hjkl in Capture mode:** When popup is open and focus is
on the option list, `j/k` navigate options (widget-internal
translation). When typing in the text field, `j/k` type
letters. This translation is widget-level — the framework
cannot know whether the user is browsing vs typing.

---

### 3.6 Category F: Display-Only (Not Focusable)

Never receive focus. Not in the focus chain.

**Widgets:** Label, GroupBox, ProgressBar, Separator,
BusyIndicator, FlowGrid, Flex, ScrollArea, StatusLabel

| Trait Method    | Value  |
|-----------------|--------|
| `focusable()`   | false  |

---

## 4. Visual States

| State                | Indicator                           |
|----------------------|-------------------------------------|
| Unfocused            | No outline                          |
| Focused (Navigation) | Blue 2px focus ring (`borders.focus`)|
| Captured (Capture)   | Thicker blue border or filled ring  |
| Disabled             | Grayed out, no focus ring           |

Every focusable widget MUST render the focus ring in
Navigation mode and the capture indicator in Capture mode.
No exceptions.

---

## 5. Escape Contract

Escape MUST always exit Capture mode. No widget may
consume Escape to prevent mode exit. After Escape:

- `keyboard_mode` is `Navigation`
- Widget's internal capture state is reset
- Focus ring replaces capture indicator
- Arrow keys navigate between widgets (not within)

---

## 6. Continuous Frames

After any state change triggered by keyboard interaction
(tab switch, value change, capture enter/exit), the widget
MUST request at least one continuous frame to ensure the
visual update renders immediately. Failing to do so causes
"delayed update" where the change only appears on the next
unrelated input event.

---

## 7. Invariants

**INV-FC-1**: Category C/D/E widgets MUST check
`cx.keyboard_mode` before handling arrows in `handle_event`.

**INV-FC-2**: Category A/B widgets MUST NOT check
`cx.keyboard_mode` for arrow handling.

**INV-FC-3**: Every focusable widget MUST render a focus
ring in Navigation mode.

**INV-FC-4**: Every capture-eligible widget MUST render a
capture indicator in Capture mode.

**INV-FC-5**: Escape MUST exit Capture mode unconditionally.

**INV-FC-6**: State changes from keyboard interaction MUST
request continuous frames.

**INV-FC-7**: Escape in Navigation mode clears focus. The
last focused widget is remembered. Next navigation input
resumes from the remembered widget.

---

## 8. Forbidden

**FORBID-FC-1**: Category C/D/E widgets handling arrows
in Navigation mode.

**FORBID-FC-2**: Any widget consuming Escape to prevent
Capture exit.

**FORBID-FC-3**: Any focusable widget without a visible
focus ring in Navigation mode.

**FORBID-FC-4**: Visual state changes without continuous
frame requests.
