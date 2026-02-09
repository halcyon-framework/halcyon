# RFC-HAL-238: Date and Time Picker Primitive Invariants

**Status:** Draft
**Layer:** Widget Primitives / Value Controls
**Scope:** Calendar Date Picker, Clock/Time Selector, Inline/Popup Value Selection
**Owner:** Input & Value UX Team
**Applies To:** Forms, Scheduling, Time Controls, Range Selectors

---

## 0. Purpose

This RFC defines the primitive semantics, structure, and resolution model for all date and time selection controls in Halcyon. These are not formatting widgets or text fields — they are structured selectors with interaction models and resolution authority.

---

## 1. Invariants

### INV-238.1: Composed Not Typed

Date/time pickers must not rely on typed input. They are composed interactive controls with structured resolution.

- Optional typing only when explicitly embedded in composition.
- Main interaction via UI elements: calendar, clock face, segmented selectors.

### INV-238.2: Popup or Inline by Context

Pickers must be embeddable either inline or via popup surface, based on parent control intent.

- Popup mode must use NavigationHost for surface resolution.
- Inline mode participates in parent layout.

### INV-238.3: Authority Over Value Resolution

Picker owns the canonical value resolution, including partial states (e.g., only date selected).

- Cannot resolve prematurely
- No formatting ambiguity allowed
- Intermediate state must be representable

### INV-238.4: Scroll and Keyboard Navigation

All calendar and time views must be fully navigable via scroll and keyboard.

- Month scroll
- Arrow key traversal
- Enter to commit
- Esc to cancel

### INV-238.5: Locale-Neutral Internal Model

Internal state must be UTC-neutral and locale-independent.

- UI renders via format adapters
- Data model uses normalized date/time structs

### INV-238.6: Controlled via Value Binding

Pickers bind to parent state via ValueBinding (HAL-207). They do not own their value.

- Full two-way binding
- Partial bindings (date-only, time-only) allowed

---

## 2. Structure

### Date Picker

- Month grid (6x7 cells)
- Year/month switcher
- Day-of-week headers (locale-aware)
- Min/max constraint projection (e.g. disable past dates)

### Time Picker

- Hour/minute selector (12h or 24h mode)
- Optional seconds
- AM/PM toggle if applicable
- Scrollable or segmented

### Composite Picker

- Combined date+time layout
- Shared commit button
- Single resolution interface

---

## 3. Projection and Surface Rules

- Must be instantiable as a popup surface using NavigationHost
- Must expose semantic focus target
- May auto-dismiss on commit or loss-of-focus
- Must support constrained navigation (e.g., min: today, max: +1 month)

---

## 4. Examples

- Inline DatePicker in form
- Popup DatePicker from button
- TimePicker inside modal dialog
- Combined DateTimePicker in event scheduler

---

## 5. Out of Scope

- Time zone selection or display
- Duration or interval pickers
- Repeating rule editors (e.g., cron, RRULE)
- Natural language parsing (e.g., "next Tuesday")

---

## 6. Status

Accepted as draft pending integration with NavigationHost popup projection.
