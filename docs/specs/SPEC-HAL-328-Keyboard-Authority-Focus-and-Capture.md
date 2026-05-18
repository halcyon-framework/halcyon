# SPEC-HAL-328: Keyboard Authority, Focus, and Capture

### *Single Source of Truth for the Entire Focus/Capture Domain*

**Author:** JC
**Status:** Binding
**Supersedes as unified reference:**
SPEC-HAL-038 (Focus Model), SPEC-HAL-089 (Focus Memory),
SPEC-HAL-126 (Tab Order), SPEC-HAL-140 (Focus vs Capture),
SPEC-HAL-176 (Keyboard Authority Modes), SPEC-HAL-184
(ListView Focus), SPEC-HAL-235 (Focus Resolution)

Those specs remain authoritative for their specific domains.
This document is the compiled operational reference — the
single place to check before writing any focus/capture code.

---

## 1. The Two States

A widget can be in one of four interaction states:

| State              | Focus | Capture | Description                        |
|--------------------|-------|---------|------------------------------------|
| Unfocused          | no    | no      | Default. No keyboard interaction.  |
| Focused            | yes   | no      | Navigation target. No key authority.|
| Focused + Captured | yes   | yes     | Widget owns the keyboard.          |
| Captured (pointer) | no    | yes     | Transient pointer capture only.    |

No other states exist. (SPEC-HAL-140 §C)

---

## 2. The Two Modes

The keyboard authority system has exactly two modes:

**INV-KBD-MODE-1**: Exactly one mode is active per
interaction domain (per window). Each window independently
tracks its mode state. Window deactivation preserves mode
for restoration on reactivation.

### 2.1 Navigation Mode

No widget owns the keyboard. Every keystroke is
interpreted as navigation intent. No widget state
mutation occurs from any keystroke.

Active bindings:

| Input            | Action                | Effect                          |
|------------------|-----------------------|---------------------------------|
| h / ArrowLeft    | focus_left            | Spatial: nearest left           |
| j / ArrowDown    | focus_down            | Spatial: nearest below          |
| k / ArrowUp      | focus_up              | Spatial: nearest above          |
| l / ArrowRight   | focus_right           | Spatial: nearest right          |
| Tab              | focus_next            | Structural: next in tree order  |
| Shift+Tab        | focus_prev            | Structural: prev in tree order  |
| i / Enter        | enter_widget          | Enter capture or scope, or activate |
| Space            | activate              | Inline activation, stay in Navigation |
| Escape           | exit_scope            | Pop one scope level; no-op at root |

**INV-KBD-MODE-3**: Navigation mode NEVER mutates widget
state. If a keystroke in Navigation mode changes any widget
value, selection, text, or visual state — the implementation
is incorrect.

### 2.2 Capture Mode

One widget exclusively owns the keyboard. All keystrokes
route to the captured widget. The widget defines what each
key does (text editing, value changes, popup navigation).

Active bindings:

| Input   | Action           | Effect                    |
|---------|------------------|---------------------------|
| Escape  | release_capture  | Exit capture, keep focus  |
| Tab       | release_and_next | Widget-first; if unhandled: release capture, focus_next, auto-capture if eligible |
| Shift+Tab | release_and_prev | Widget-first; if unhandled: release capture, focus_prev, auto-capture if eligible |
| All others | widget-defined | Routed to captured widget |

**INV-KBD-MODE-10**: hjkl bindings exist ONLY in the
Navigation layer. In Capture mode, h/j/k/l are ordinary
character keys routed to the widget.

### 2.3 Key Handling in Capture Mode

When a key is pressed in Capture mode:

1. **Escape:** unconditional release (§3.2). Always.
2. **Tab / Shift+Tab:** widget-first, then framework (§3.7).
3. **Modifier combo (Ctrl/Alt/Meta + key):**
   a. Dispatch to captured widget first
   b. If widget returns false → binding registry lookup
   at App scope
   c. If binding found → execute action
   d. If no binding → drop silently
4. **All other keys (plain, Shift+key):**
   a. Dispatch to captured widget
   b. If widget returns false → drop silently
   c. No fallback navigation, no action dispatch

The distinction: modifier combos are potential app-level
commands (save, undo, quit). Plain keys are widget content
(typing, value changes). Modifiers fall through to the
app. Plain keys do not.

When the full Action System (020A-D) is implemented, this
distinction becomes unnecessary — the scope stack handles
fallthrough naturally for ALL keys.

---

## 3. Mode Transitions

All transitions are actions. No direct mutation of mode
state. No hardcoded key handlers. No bypass paths.
(SPEC-HAL-176 §4, INV-KBD-MODE-2)

### 3.1 Navigation → Capture

**Trigger:** i / Enter on a `capture_eligible` widget.
**Action:** `enter_widget`

1. Identify focused widget
2. Check `capture_eligible()`:
    - **true** → set Capture mode, call `on_capture_enter`,
      switch binding layer to `capture`
    - **false**, `defines_focus_scope() == true` → push
      scope, focus scope's entry widget, stay Navigation
    - **false**, not scope → execute `activate` instead
      (Button fires click, Checkbox toggles)
6. If none of the above apply (widget is focusable but
   declares no activation, capture, or scope):
    - enter_widget is a no-op
    - Mode stays Navigation
    - No event fires

**Pointer-initiated:** Mouse click on a capturable widget
immediately enters Capture. The transition goes through
the action system. (SPEC-HAL-176 §4.1)

**i / Enter equivalence (formal rule):** In Navigation
mode, `i` and `Enter` both map to `enter_widget`. The
framework makes no distinction between them. Any
divergent behavior is a bug. In Capture mode, `i` types
the letter (Category D) or is widget-defined; `Enter` is
widget-defined per category (§11).

**No phantom input on capture entry:** When `i` triggers
`enter_widget`, `dispatch_engine_action` returns true and
`route_input_event` is skipped. The captured widget
receives `on_capture_enter` but does NOT receive the
triggering `i` character as a Text event. The first
keystroke routed to the widget in Capture is the NEXT
key the user presses.

**No re-entry from Capture:** `enter_widget` is bound in
the Navigation binding layer only. The Capture layer does
NOT contain `enter_widget`. In Capture, pressing `i` or
`Enter` is an ordinary key handed to the widget — there
is no "double-enter" of Capture.

**Focus stability during capture entry.** If focus moves
away from the widget during on_capture_enter (via
redirect_focus, rebuild, or programmatic change), the
framework detects this after the callback returns.
Capture is released immediately — a widget cannot hold
capture without focus (§3.9 invariant). on_capture_leave
is called on the original widget.

### 3.2 Capture → Navigation

**Trigger:** Escape
**Action:** `release_capture`

Semantics are absolute and non-negotiable:

- Release keyboard capture
- Return to Navigation mode
- Focus REMAINS on the same widget
- **No rollback**
- **No cancellation**
- **No state reset**
- **No clearing of input**
- **No widget-specific Escape behavior**

Escape means exactly one thing: release keyboard authority.
The widget keeps its current state. Undo is Ctrl+Z, not
Escape. (SPEC-HAL-176 §4.2, INV-KBD-MODE-4)

The framework releases capture UNCONDITIONALLY. No widget
consultation. No `offer_capture_escape`. No veto.

Side effects of leaving capture (popup closing, caret
hiding) happen in `on_capture_leave` — a notification,
not a request.

### 3.3 Inline Activation

**Trigger:** Space in Navigation mode, or i/Enter on a
non-capturable non-scope widget.
**Action:** `activate`

- Fire the widget's primary action
- Do NOT change authority mode
- Remain in Navigation mode

Examples: Button press, Checkbox toggle, Switch toggle.

### 3.4 Transition Diagram

```
Navigation Mode
  │
  ├─ i/Enter on capturable ──→ Capture Mode
  │                              │
  │                              └─ Escape ──→ Navigation
  │                                  (focus unchanged, state preserved)
  │
  ├─ i/Enter on scope container ──→ push scope (stay Navigation)
  │
  ├─ i/Enter on non-capturable ──→ activate (stay Navigation)
  │
  ├─ Space ──→ activate (stay Navigation)
  │
  ├─ hjkl/arrows ──→ spatial focus move
  │
  ├─ Tab/Shift-Tab ──→ structural focus move
  │
  └─ Escape ──→ pop scope (or no-op at root)

Mouse click on capturable ──→ Capture Mode (direct)
```

### 3.5 Pointer Click During Capture

If the user clicks a different widget while in Capture mode:

1. Capture is released for the current widget
   (on_capture_leave fires)
2. Focus moves to the clicked widget (on_blur/on_focus fire)
3. If the clicked widget is capture_eligible, Capture is
   immediately entered on the new widget
   (on_capture_enter fires)
4. If the clicked widget is not capture_eligible, mode
   returns to Navigation

This is the standard behavior: click always wins. The
transition goes through the action system
(INV-KBD-MODE-6).

If the clicked widget is not capture_eligible:
- Capture is released (on_capture_leave)
- Focus moves to clicked widget (on_blur/on_focus)
- Mode returns to Navigation
- The click is a NORMAL pointer interaction — if the
  widget has click behavior (Button fires on_click,
  Checkbox toggles), that behavior fires. The widget
  receives the pointer event normally.

Single click = release capture + focus + interact.
The user does not need to click twice.

### 3.6 Captured Widget Destruction

If the captured widget is destroyed while in Capture mode:

1. Capture is released automatically
2. keyboard_mode returns to Navigation
3. on_capture_leave is NOT called (widget no longer exists)
4. Focus follows SPEC-HAL-126 INV-F12: relocate to nearest
   eligible neighbor or None

### 3.7 Tab During Capture (Auto-Capture Chain)

When Tab is pressed in Capture mode:

1. Offer Tab to the captured widget. If the widget
   handles it (returns true), Tab is consumed. Done.
2. If the widget does not handle Tab:
   a. Release capture (on_capture_leave fires)
   b. Execute focus_next (structural navigation)
   c. If the newly focused widget has
   `capture_eligible() == true`, immediately enter
   Capture on it (on_capture_enter fires)
   d. If not capture_eligible, mode returns to Navigation

This enables seamless form Tab-through: the user edits
TextField A, presses Tab, and TextField B is immediately
ready for editing — no `i` needed on each field.

Shift+Tab follows the same pattern with focus_prev.

The auto-capture chain ONLY fires when Tabbing FROM a
captured widget. Tab in Navigation mode never auto-captures
(INV-CAPTURE-EXPLICIT-ONLY still holds for Navigation).

**Target resolution and chain breaks:**

- Auto-capture targets whatever focus_next resolves to
  (standard structural traversal, non-focusable skipped)
- If focus_next reaches a non-capturable widget, mode
  returns to Navigation. Subsequent Tabs are normal.
  Auto-capture is an optimization for consecutive
  capturable widgets, not a guarantee.
- If focus_next resolves to None (end of chain), capture
  releases, no new focus acquired.

### 3.8 Widget-Initiated Capture Release

Two release paths exist:

1. **User-initiated** via Escape: unconditional, no
   rollback (§3.2). The framework releases capture
   without consulting the widget.
2. **Widget-initiated** via `cx.release_keyboard_capture()`:
   voluntary completion of an editing transaction.
   Examples: ComboBox commits the selected item on Enter,
   SpinBox commits the parsed value on Enter, single-line
   TextField confirms its content.

Both paths go through the framework's release machinery
(on_capture_leave fires, keyboard_mode returns to
Navigation, binding layer flips back). Neither is a
bypass — the widget cannot "secretly" stay captured after
calling release.

### 3.9 Programmatic Focus Change During Capture

**Invariant:** Capture requires focus. A widget cannot
remain captured without focus.

If focus moves away by any means while a widget is
captured — programmatic `request_focus_for_widget`,
validation error redirect, screen transition,
`clear_focus` — capture is released first
(on_capture_leave fires) and mode returns to Navigation
before the focus move completes.

Auto-capture on focus change happens only via Tab (§3.7)
or pointer click (§3.5). Programmatic focus moves do NOT
auto-capture the new target.

### 3.10 Overlay Interaction with Capture

When a transient overlay (context menu, tooltip surface
with input, popup with its own scope) opens while a widget
is captured, capture is **suspended**, not released:

1. The overlay's scope takes precedence
2. Capture state is preserved (caret position, edit text,
   selection, scroll)
3. When the overlay dismisses, if the suspended widget
   still exists and is still focused, capture **resumes**
   (on_capture_enter is NOT re-fired — capture is
   restored, not re-entered)
4. If the suspended widget was destroyed or lost focus
   while the overlay was active, capture is released
   normally (§3.6 / §3.9)

This preserves the editing context across transient
overlays so the user does not lose work to incidental UI.

Note: capture state suspension/restoration is framework-
internal bookkeeping. Widgets MUST NOT mirror this state
in their own fields (see §12.6, INV-FC-NO-PARALLEL-STATE).

---

## 4. Focus: What It Is and What It Isn't

**Focus is a pointer, not a weapon.** (SPEC-HAL-140 AUTH-140-1)

Focus identifies the navigation target. It grants
NO authority over any input stream.

**INV-FOCUS-NO-AUTHORITY**: Focus MUST NOT grant scroll,
wheel, drag, or keyboard authority.

**INV-FOCUS-STABILITY**: Focus changes MUST NOT mutate
scroll, layout, or value state.

**INV-FOCUS-VISIBILITY-ONLY**: Focus reveal may ensure
visibility (scroll-to-reveal). It may not reposition
unnecessarily.

**INV-F0** (SPEC-HAL-126): Focus is a singleton. Zero or
one widget has focus. Never more, never fractional, never
inferred.

---

## 5. Capture: What It Is

Capture is exclusive authority over one or more input
streams. (SPEC-HAL-140 §E)

**INV-CAPTURE-EXPLICIT-ONLY**: Capture entered only via
explicit activation (click, Enter, i). Never on focus
entry. Never on hover. Never implicitly.

**INV-CAPTURE-EXCLUSIVE**: While captured, input MUST NOT
leak to ancestors or siblings.

**FORBID-KBD-IMPLICIT-CAPTURE**: No widget enters Capture
by receiving focus. Focus alone grants no keyboard
authority. (SPEC-HAL-176 §11)

**Hover is independent of capture.** Pointer hover
operates normally during keyboard capture: a Button
hovered while a TextField holds keyboard capture still
shows its hover affordance. Hover state and capture state
are orthogonal — neither suppresses the other.

**Keyboard capture is independent of pointer and scroll
capture.** They are separate authority domains
(SPEC-HAL-140 INV-CAPTURE-DOMAINED). A widget may hold
keyboard capture while another widget holds pointer
capture (e.g., during a drag). Scroll capture is likewise
independent.

---

## 6. Escape Semantics

Escape is the structural unwind operator. It is NOT a
semantic action (cancel, revert, clear, close).

### In Capture Mode
Release capture. Return to Navigation. Focus stays. State
stays. No widget-specific behavior. Period.
(SPEC-HAL-176 §4.2, INV-KBD-MODE-4)

### In Navigation Mode, Inside a Scope
Pop one focus scope level. Focus returns to the scope's
parent. (SPEC-HAL-176 §5.2, INV-KBD-MODE-5)

### In Navigation Mode, Root Scope
No-op. Nothing to pop. Focus stays where it is.
(SPEC-HAL-176 §5.2)

### Escape NEVER:
- Defocuses (removes focus entirely)
- Writes focus memory
- Cancels edits
- Reverts values
- Closes popups directly (popup closes as side effect
  of on_capture_leave, not as Escape behavior)
- Is consumed by widgets to prevent mode transition

**FORBID-KBD-ESCAPE-SEMANTICS**: No widget may override
Escape to perform state changes. Escape is structurally
reserved for authority/scope transitions.
(SPEC-HAL-176 §11)

---

## 7. Focus Memory

Focus memory exists ONLY for window activation/deactivation.
(SPEC-HAL-089)

### Writes
- Window deactivation: remember focused widget, blur it

### Restores
- Window activation: restore if no widget focused, no
  active scope, widget still exists and focusable

### Never
- ESC does NOT write focus memory (SPEC-HAL-089 §5.1 rule 3)
- ESC does NOT read focus memory
- Navigation does NOT use focus memory
- There is no "park and resume" mechanism

---

## 8. Navigation: Spatial and Structural

Two independent navigation systems coexist.
(SPEC-HAL-176 §7.3)

### 8.1 Spatial Navigation (hjkl / arrows)

Consults post-layout paint rects. Operates within the
current focus scope only.

**Algorithm** (SPEC-HAL-176 §7.1):

1. Get paint rect of focused widget
2. Enumerate focusable widgets in current scope
3. Filter by direction using EDGES (not centers):
    - focus_left: candidates whose **right edge ≤** current left edge
    - focus_right: candidates whose **left edge ≥** current right edge
    - focus_up: candidates whose **bottom edge ≤** current top edge
    - focus_down: candidates whose **top edge ≥** current bottom edge
4. Select nearest by distance (primary axis projected,
   secondary as tiebreaker)
5. No candidate → no-op (no wrap)

**INV-SPATIAL-2**: Operates within current scope only.
Does not cross scope boundaries.

**INV-SPATIAL-3**: No wrap. Leftmost widget + Left = no-op.

### 8.2 Structural Navigation (Tab / Shift-Tab)

Follows widget tree order, not layout. (SPEC-HAL-126)

- `tab_index` controls order (0 = default, negative = skip)
- Layout geometry is irrelevant (INV-F3)
- Wrapping forbidden by default (INV-F7)
- Inside a focus scope: Tab is trapped (INV-F8)

### 8.3 Tree-Structured Navigation (SPEC-HAL-326)

When containers declare `layout_axis()`, directional
navigation follows the tree structure instead of pure
spatial distance. This provides deterministic, explainable
navigation within well-structured layouts.

- Vertical container + Down → next sibling
- Horizontal container + Right → next sibling
- Cross-axis → exit container to parent level
- Sticky cursor: cross-axis entry picks the child nearest
  to the source widget's x-position

Tree navigation is preferred over spatial when available.
Spatial is the fallback when no container declares an axis.

**INV-TREE-NAV-SCOPE:** Tree-structured navigation
operates within the current focus scope only, matching
INV-SPATIAL-2. It MUST NOT cross scope boundaries. When
tree navigation reaches the scope boundary (no more
siblings in the scope), it returns no-op — same as
spatial at the edge.

### 8.4 Navigation Resolution Priority

1. Tree-structured navigation (§8.3) runs first when any
   ancestor of the focused widget declares `layout_axis()`.
2. If tree navigation returns no target, spatial navigation
   (§8.1) is the fallback — but ONLY for Up/Down. Left/Right
   never falls back to spatial (prevents chaotic cross-layout
   jumps).
3. If no ancestor declares `layout_axis()`, spatial
   navigation is the sole resolver.
4. Structural navigation (Tab, §8.2) is always independent
   and runs on its own bindings.

### 8.5 Initial Focus Acquisition

If no widget is focused and a navigation key is pressed:

- **Tab / Shift+Tab:** Focus the first / last focusable
  widget in tree order (SPEC-126 INV-F5/F6).
- **hjkl / arrows:** Focus the first focusable widget in
  the current scope. The spatial resolver has no origin
  point without a focused widget, so the first widget in
  tree order is used as the entry point.
- **i / Enter / Space:** No-op (nothing to activate or
  enter).

This applies to app startup and after all focus is
cleared (e.g., clicking empty space).

---

## 9. Focus Scopes

Focus scopes are bounded regions where Tab is trapped and
arrows navigate internally. (SPEC-HAL-126 §6, SPEC-HAL-176 §5)

### Scope Stack
Entering a compound widget pushes a scope. Escape pops it.
Scopes are a stack, not a flat set.

### Entry
When i/Enter targets a scope container
(`defines_focus_scope() == true`):
- Push the scope
- Focus moves to scope's entry widget (INV-F9)
- Authority stays Navigation (children are navigable)

### Exit
Escape pops the scope. Focus returns to the parent scope's
remembered position. (SPEC-HAL-089 §9)

### Tab Containment
Tab/Shift-Tab is trapped inside the scope (INV-F8).
Tab alone cannot exit a scope — only Escape can (INV-F10).

### Mutual Exclusion
A widget may be `capture_eligible` OR `defines_focus_scope`.
Never both. (SPEC-HAL-176 §6.3)

---

## 10. Widget Declarations

Every widget declares its interaction contract through
trait methods:

```rust
fn focusable(&self) -> bool;          // default: false
fn capture_eligible(&self) -> bool;   // default: false
fn defines_focus_scope(&self) -> bool;// default: false
fn accepts_keyboard_activation(&self) -> bool; // default: false
fn focus_indicator_geometry(            // default: own_rect, theme radius
    &self,
    own_rect: RectF,
) -> FocusIndicatorGeometry;
```

These are static declarations, not runtime queries
(INV-KBD-MODE-7). `focus_indicator_geometry` may read
internal widget state (e.g., which row of a list is the
focus target) but MUST NOT depend on transient interaction
state in a way that violates the same invariant.

### 10.1 Activation vs Capture Entry

`on_keyboard_activate()` fires when i/Enter targets a
non-capturable widget (Category A, or Category S outside
scope). It performs the widget's primary action (click,
toggle, tab switch).

`on_capture_enter()` fires when i/Enter targets a
capture-eligible widget (Categories C, D, E). It
transitions the widget into its editing/interactive state.

A widget receives ONE of these, never both. The framework
decides based on `capture_eligible()` and
`defines_focus_scope()` (§3.1).

---

## 11. Widget Categories

### 11.1 Category A: Activation-Only

Activate on i/Enter/Space. No capture. No scope.

**Widgets:** Button, Checkbox, Switch

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | false |
| `defines_focus_scope()`         | false |
| `accepts_keyboard_activation()` | true  |

Navigation: arrows → framework navigates. i/Enter/Space →
activate. Escape → pop scope or no-op.

### 11.2 Category S: Scope Containers

Compound widgets with internal navigable items. i enters
the scope. Arrows navigate within. Escape exits.

**Widgets:** SegmentedControl, RadioGroup, TreeView, ListView, BreadcrumbBar

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | false |
| `defines_focus_scope()`         | true  |
| `accepts_keyboard_activation()` | true  |

Outside scope: arrows → framework navigates. i → enter
scope. Inside scope: arrows → navigate within widget.
i/Enter → activate item. Escape → exit scope.

**Temporary behavior (until scope stack Phase 3):**

Until `defines_focus_scope` is wired into the framework's
ENTER_WIDGET handler, Category S widgets operate as follows:

- `defines_focus_scope()` returns true (declaration ready)
- `capture_eligible()` returns false
- `accepts_keyboard_activation()` returns true
- When focused, arrows are handled by the widget directly
  in `handle_event` WITHOUT checking keyboard_mode
  (known violation of INV-KBD-MODE-3)
- i/Enter triggers `on_keyboard_activate` (activate the
  currently highlighted item)
- Escape returns false (framework handles scope pop or
  no-op)
- At container boundaries (first/last item), arrow handler
  returns false so the framework navigates to the next
  widget

This is explicitly a transitional workaround. When scope
stack lands, these widgets stop handling arrows in
handle_event entirely — the scope mechanism handles it.

### 11.3 Category C: Value-Editing

Arrows change values. Only in Capture mode.

**Widgets:** Slider, RangeSlider, SpinBox, TimePicker

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | true  |
| `defines_focus_scope()`         | false |
| `accepts_keyboard_activation()` | false |

Navigation: arrows → framework navigates (return false).
i/Enter → enter Capture. Capture: arrows → change value.
Escape → release Capture.

**handle_event MUST** check `cx.keyboard_mode == Capture`
before handling ANY key for value changes.

**hjkl in Capture:** In Capture, hjkl are received as
ordinary Text events. Widgets MAY translate them internally
(e.g., h/l as decrement/increment for Slider) or ignore them.
Arrow keys are the primary value-change mechanism.

**SpinBox special case:** SpinBox is Category C with
embedded text editing. In Capture mode:
- Arrow Up/Down: increment/decrement value
- Typed digits: replace value text in embedded field
- Enter: commit the edited value (widget-internal)
- hjkl: received as text — 'h'/'l' are ignored or
  treated as invalid input, 'j'/'k' are ignored
- Backspace/Delete: edit text in embedded field

The embedded TextField is NOT independently focusable.
SpinBox manages it internally. text_engine must be
available in on_capture_enter for the TextField's
layout cache rebuild.

**Enter in Capture (per-widget):**
- Slider: no-op
- SpinBox: commit parsed value, release capture
- TimePicker: commit, release capture

### 11.4 Category D: Text-Input

All keyboard input requires Capture mode.

**Widgets:** TextField, TextArea, TagInput

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | true  |
| `defines_focus_scope()`         | false |
| `accepts_keyboard_activation()` | false |

Navigation: ALL keys → return false (framework navigates).
i/Enter → enter Capture. Capture: type text, move cursor.
Escape → release Capture.

**handle_event MUST** check `cx.keyboard_mode == Capture`
before handling ANY keyboard input.

**Enter in Capture (per-widget):**
- TextField (single-line): commit content, release capture
- TextArea: insert newline, stay captured
- TagInput: commit current tag, stay captured

### 11.5 Category E: Popup

Popup opens on capture entry. Closes on capture leave.

**Widgets:** ComboBox, DatePickerField, ColorPickerField

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | true  |
| `defines_focus_scope()`         | false |
| `accepts_keyboard_activation()` | false |

Navigation: ALL keys → return false. i/Enter → enter
Capture, `on_capture_enter` opens popup. Capture: arrows
navigate popup items, text types in field. Escape →
release Capture, `on_capture_leave` closes popup.

Popup opening/closing is a SIDE EFFECT of capture
enter/leave — not an Escape or Enter override.

**hjkl in Capture:** In Capture, hjkl are received as Text
events. When the popup option list has focus (browsing
mode), the widget SHOULD translate j/k to Down/Up internally
for option navigation. When the text field has focus
(typing mode), hjkl type letters. This is a widget-internal
decision based on focus_zone, not a framework mechanism.

**Enter in Capture (per-widget):**
- ComboBox: commit highlighted option, close popup, release capture
- DatePickerField: commit selected date, close popup, release capture
- ColorPickerField: commit selected color, close popup, release capture

### 11.6 Category F: Display-Only

Not focusable. Not in focus chain.

**Widgets:** Label, GroupBox, ProgressBar, Separator,
BusyIndicator, FlowGrid, Flex, ScrollArea, StatusLabel

### 11.K Category K: Single-Stroke Capture

Capture mode is entered for the purpose of binding one keystroke. The first non-modifier Key Down captures the combination as a value and releases capture programmatically.

**Widgets:** KeybindEditor (SPEC-HAL-329)

| Declaration                     | Value |
|---------------------------------|-------|
| `capture_eligible()`            | true  |
| `defines_focus_scope()`         | false |
| `accepts_keyboard_activation()` | false |

Navigation: ALL keys → return false (framework navigates). `i` / Enter → enter Capture. Capture: modifier Key Down/Up → tracked internally; non-modifier Key Down → build value, fire callback, release capture programmatically. Escape → framework releases unconditionally (§3.2); value unchanged. Tab / Shift+Tab → return false; framework handles (§3.7); value unchanged.

**handle_event MUST** check `cx.keyboard_mode == Capture` before treating any key as a binding intent.

**Escape and Tab are not capturable as bindings via Category K widgets.** Both are framework-reserved per §3.2 and §3.7. A future SPEC could introduce a "raw capture" sub-mode to lift this restriction; until then, this is a documented limitation of Category K.

---

## 12. Visual Indication of Focus and Capture

Focus and capture indication is **widget-owned and intrinsic**. Every focusable widget indicates its Navigation-focus and Capture state by modulating an element it already paints in its resting (unfocused, uncaptured) visual signature. The framework provides state queries; it does not paint indicators.

This supersedes the framework-owned indicator design from prior versions of this section. The framework-paint approach produced focus rings visually disjoint from the widgets they indicated, especially on non-text controls where a rectangular outline around a slider, checkbox, or radio button reads as noise rather than as a property of the widget itself. The corrected design returns visual authority to the widget while keeping state authority in the framework.

### 12.1 Principle

Every widget has a resting visual signature: borders, fills, shadows, accent colors, sculpting, gradient stops. Focus and capture states are expressed by **one coordinated emphasis pass** — a single, synchronized modulation of one or more existing properties, never by adding a new primitive.

- No new borders, rings, overlays, glows, shadows, or geometries are added when a widget enters Navigation focus or Capture.
- The widget's primitive count, types, and z-layers must not change between resting and focused / captured states.
- Every primitive that participates in the emphasis pass must exist in the widget's resting paint at perceptible intensity. A primitive at zero alpha / zero spread in resting that "appears" on focus is treated as a new primitive and is forbidden.
- Multiple primitives MAY participate in the emphasis pass as long as they respond to the SAME state signal in coordination — shadow intensifies AND fill saturates AND border thickens together, never independently. The pass is one coherent shift in the widget's appearance.

### 12.2 State Queries

The widget reads focus and capture state from the framework, never from local mirror fields:

- In paint: `cx.is_focused()`, `cx.has_capture()`.
- In event handlers: `cx.keyboard_mode == KeyboardAuthorityMode::Capture`, `cx.keyboard_mode == KeyboardAuthorityMode::Navigation`.

Queries are consulted at the point of use. A widget MAY keep a `self.focused: bool` updated by `on_focus` / `on_blur` callbacks where that flag drives behavior orthogonal to the focus/capture visual (e.g., caret-blink scheduling, hover-suppression while focused). The flag MUST NOT be the sole input to the focus/capture visual — that consults `cx.is_focused()` / `cx.has_capture()` directly.

### 12.3 Canonical Pattern for Bordered Controls

Capture-eligible controls with an intrinsic border (TextField, TextArea, ComboBox trigger, SpinBox value-field, embedded value-fields inside Slider / RangeSlider, DatePickerField trigger, ColorPickerField trigger, TimePicker, TagInput) consult `Theme::control_border(focused, captured, error) -> (Color, f32)` as the canonical source for the border color and width of their intrinsic border draw.

The function returns:

| Branch              | Color                   | Width                                 |
|---------------------|-------------------------|---------------------------------------|
| `error == true`     | `colors.semantic.error` | `1.0`                                 |
| `captured == true`  | `colors.borders.focus`  | `focus_ring.captured_width` (= `2.0`) |
| `focused == true`   | `colors.borders.focus`  | `focus_ring.focused_width`  (= `1.0`) |
| default             | `colors.borders.default`| `1.0`                                 |

Captured returns the same COLOR as focused; only the width thickens. There is no orange "capture color". The previous `theme.focus_ring.capture_color` field is removed (FORBID-FC-CAPTURE-COLOR).

The widget pushes its border with the returned color and width at its normal border z-layer (not at `LAYER_FOCUS`). Other intrinsic elements (background, inset shadow, content) are unchanged across focus/capture states unless the widget category in §12.4 specifies otherwise.

### 12.4 Per-Widget Indication Patterns

The modulated properties depend on the widget's resting signature. Each widget defines a coordinated emphasis pass — one to several existing properties modulating in concert under focus / capture. The pass design is per-widget and must be approved as part of the widget's migration. Uniform constraints: every modulated property must exist in the resting paint at perceptible intensity; primitive count / types / z-layers do not change; the modulations respond to the same state signal (`cx.is_focused()` / `cx.has_capture()`).

| Category | Representative widgets | Resting signature | Coordinated emphasis pass (focus / capture) |
|----------|------------------------|-------------------|----------------------------------------------|
| Text inputs | TextField, TextArea, ComboBox trigger, SpinBox value-field, DatePickerField, ColorPickerField, TimePicker, TagInput, embedded slider value-fields | Intrinsic 1px border + inset shadow + content area | `Theme::control_border` per §12.3 — border color swaps `borders.default` → `borders.focus`, width thickens `1.0` → `2.0` in Capture. The existing inset shadow MAY also intensify in coordination if the widget's design calls for it. |
| Continuous-value controls | Slider, RangeSlider, radial gauges | Track sculpting (shadow edges + highlight edges) + thumb + accent fill | **Coordinated:** track sculpting edges intensify (`borders.shadow` → toward `borders.focus`-tinted shadow, or alpha/spread bump), AND accent fill saturates from `accents.primary` toward `accents.hover`. Both modulations are in the same emphasis pass. |
| Activation toggles | Checkbox, Switch | Box / rail border + checkmark / knob | Box / rail border color swaps `borders.default` → `borders.focus`; width MAY thicken to `focus_ring.focused_width`. Sculpting edges (if present) MAY intensify in coordination. |
| Activation buttons | Button | Gradient stops + sculpted highlight/shadow border | Sculpted highlight stop swaps to `borders.focus`; gradient stops MAY tint coordinately. |
| Scope containers | RadioGroup, SegmentedControl, TabBar, BreadcrumbBar | Active item's existing emphasis (selected fill, active tab background, member border) | Focused internal item's existing emphasis intensifies via coordinated modulation of its intrinsic border + background. |
| Popup contents | ComboBox option list, DatePicker grid, color picker swatches | Item resting background + hover state | Highlighted item's existing hover background intensifies; no new ring around the popup or the highlighted item. |
| List / tree rows | ListView, TreeView rows / cells | Row resting background, alternating-row fill, hover background | Focused row's existing hover-state background intensifies; row separator color MAY tint coordinately. |
| Display-only | Label, GroupBox, ProgressBar, Separator, BusyIndicator, FlowGrid, Flex, ScrollArea, StatusLabel | — | None — Category F widgets are not focusable. |

### 12.5 Composite Widget Internal Focus

Per INV-F0, framework focus is on a single widget. Composite widgets (ListView, TreeView, RadioGroup, TabBar, SegmentedControl) hold framework focus on the composite itself; the internal focused element is widget-internal state owned by the composite.

The composite paints the focused internal element's modulated property per §12.4 — the focused row's background intensifies, the focused radio's border thickens, the active tab's emphasis sharpens. The framework does not paint anything for internal focused elements. The composite's `paint()` method consults `cx.is_focused()` (the composite is the focused widget) and applies the modulation to whichever internal element is the current internal target.

### 12.6 Invariants

**INV-FC-NO-PARALLEL-STATE.** Widgets MUST NOT maintain `in_capture` / `editing` / `captured` / equivalent boolean fields tracking focus or capture state. Capture state is queried at the point of use via `cx.has_capture()` (paint) or `cx.keyboard_mode == KeyboardAuthorityMode::Capture` (event handlers). The widget MAY keep `self.focused: bool` updated by `on_focus` / `on_blur` for orthogonal purposes (caret-blink scheduling, hover suppression), but MUST NOT make it the sole input to focus/capture visual indication.

**INV-FC-NO-NEW-GEOMETRY.** Every primitive that participates in the focus/capture emphasis pass MUST exist in the widget's resting (unfocused, uncaptured) paint at perceptible intensity. The widget's primitive count, primitive types, and primitive z-layers MUST NOT change between resting and focused / captured states. Adding a new border, ring, overlay, glow, or shadow on focus or capture entry is forbidden.

A primitive emitted at zero alpha or zero spread at rest, becoming visible only on focus, is treated as new geometry — at zero it effectively does not exist, so its visual appearance on focus is an addition. Reference rule: would the primitive be visually distinguishable from "not painted" in resting state? If no, the primitive does not exist in resting and cannot participate in the emphasis pass.

**INV-FC-CONTROL-BORDER.** Controls with an intrinsic border (the categories listed in the first row of §12.4) consult `Theme::control_border(focused, captured, error)` as the canonical source for border color and width. Direct selection of border color or width based on focus/capture state outside this helper is forbidden; centralization of the branch logic in one helper is required so future SPEC adjustments propagate uniformly.

**INV-FC-SINGLETON.** A widget's focus/capture visual indication is a single coordinated emphasis pass per frame. The pass MAY modulate multiple existing primitives in concert (shadow + fill + border + sculpting, etc.) provided that:

1. Every modulated primitive exists in the widget's resting paint at perceptible intensity (INV-FC-NO-NEW-GEOMETRY).
2. All modulated primitives respond to the same state signal (`cx.is_focused()` / `cx.has_capture()`). They modulate together, not independently — they cannot represent different states.
3. The total visual change between resting and focused / captured remains coherent (one shift, not a chaotic ensemble). Subtle and coordinated, not loud.

"Singleton" refers to the emphasis pass, not to the primitive count. The intent is to express one state change clearly. The choice of which primitives participate is per-widget design.

**INV-FC-NO-OVERLAY-PAINT.** No widget paints at `LAYER_FOCUS` for the purpose of focus or capture indication. Indication occurs through the widget's existing primitives at their normal z-layers.

**INV-FC-2 (retained, restated for widget-owned context).** Every focusable widget MUST exhibit a visible focus indication when it is the focused widget in Navigation mode. Composite widgets satisfy this through internal-element modulation per §12.5. "Invisible focus" on a focusable widget is forbidden.

**INV-FC-3 (retained, restated).** Every focusable widget MUST exhibit a visible capture indication, distinct from its focus indication, when it is the focused widget in Capture mode. Distinction may be by intensity (a wider border, a more saturated fill, a stronger background), not by adding a new primitive.

**INV-FC-7 (retained).** `on_capture_enter` and `on_capture_leave` MUST receive an `EventContext` that includes `text_engine`.

### 12.7 Prohibitions

**FORBID-FC-NEW-PRIMITIVE.** No widget shall introduce a new visual primitive (border, ring, shadow, overlay, glow, gradient layer) on focus or capture entry. The primitive set the widget paints in resting is the same set it paints in focused and captured states; only the attributes (color, alpha, width, spread) of those primitives may modulate. A primitive emitted at imperceptible intensity in resting that becomes perceptible only on focus violates this rule — at imperceptible intensity it is effectively new.

**FORBID-FC-CAPTURE-COLOR.** `theme.focus_ring.capture_color` is removed. The captured state uses `colors.borders.focus` — same color as focused, distinguished only by width.

**FORBID-FC-PARALLEL-STATE.** No `in_capture`, `captured`, `editing_focus`, or equivalent boolean fields kept on widgets for the purpose of paint or event gating on capture status. Queries through `cx.has_capture()` / `cx.keyboard_mode` only.

**FORBID-FC-WIDGET-ANIMATION.** No per-widget focus-alpha animation field (`focus_t: Cell<f32>` / `focus_anim: Cell<Option<TransitionHandle>>` or equivalent). Focus/capture transitions are instantaneous at paint time. Smooth visual transitions, where desired, ride on the widget's existing animator handles (e.g., a `hover_t` color lerp the widget already uses for hover) — never on a new dedicated focus animator.

**FORBID-FC-FRAMEWORK-INDICATOR.** The framework does not paint focus or capture indicators. The infrastructure listed in §12.8 is to be removed as widgets complete their intrinsic migrations.

### 12.8 Framework Infrastructure Deprecation

The following framework infrastructure is deprecated. It is to be removed once every widget has migrated to widget-owned intrinsic indication per this section:

- `Widget::focus_indicator_geometry` trait method.
- `Widget::paints_own_focus_indicator` trait method.
- `FocusIndicatorGeometry` struct.
- `PaintContext::paint_focus_indicator_for` method and the invocation site inside `paint_node`.
- `theme.focus_ring.capture_color` field.

Surviving theme fields:

- `theme.colors.borders.focus` — canonical "focused / captured" color, consulted by widgets for intrinsic emphasis (color swap, sculpting highlight, popup row background intensification, etc.).
- `theme.focus_ring.focused_width` (`= 1.0`) and `theme.focus_ring.captured_width` (`= 2.0`) — canonical intrinsic-border widths consulted by `Theme::control_border` and by other widgets that thicken an intrinsic border under focus or capture.

The `focus_ring` namespace may be renamed in a future amendment (e.g., to `focus_border_width` and `capture_border_width`) once the framework "ring" terminology no longer reflects the indication mechanism. Out of scope for this amendment.

---

## 13. EventContext Requirements for Lifecycle Callbacks

ALL lifecycle callbacks that create an EventContext MUST
provide a COMPLETE context:

| Callback              | text_engine | animation | keyboard_mode |
|-----------------------|-------------|-----------|---------------|
| on_capture_enter      | REQUIRED    | optional  | Capture       |
| on_capture_leave      | REQUIRED    | optional  | Navigation    |
| on_focus              | optional    | optional  | current       |
| on_blur               | optional    | optional  | current       |
| on_keyboard_activate  | optional    | optional  | Navigation    |

"REQUIRED" means the EventContext MUST include it. Widgets
that call `cx.text_engine()` will panic if it's absent.

"optional" means the callback may function without it, but
providing it is preferred for future-proofing.

**INV-FC-7**: on_capture_enter and on_capture_leave MUST
receive text_engine. This is the root cause of SpinBox
panic — handle_engine_action created EventContext without
text_engine.

---

## 14. Composite Widget Focus Targets

Composite widgets (ListView, TreeView, RadioGroup, TabBar, SegmentedControl) hold framework focus on a single widget per INV-F0 — the composite itself. Internal navigation among items mutates internal state (focused row, active tab, focused member) without violating the focus singleton.

Visual indication for the internal focused element follows §12.4 / §12.5: the composite paints the internal element's existing emphasis at intensified levels when the composite is itself the focused widget. There is no separate "composite focus mechanism" — the widget's own paint method is the mechanism.

Composite-specific rules unchanged from prior versions of this section:

- Focus enters only via explicit interaction.
- Navigation within is relative to internal structure.
- Scroll does not move focus.
- Focus is anchored by identity (RowId, ColumnId, WidgetId), not by index or pixel position.
- Virtualization must not destroy focus.

(SPEC-HAL-184)

---

## 15. Continuous Frames

The FRAMEWORK requests continuous frames after:
- Mode transition (Navigation → Capture or reverse)
- Focus change (request_focus_for_widget)
- Scope push/pop

Widgets ALSO request continuous frames after:
- Internal state changes from keyboard input (tab switch,
  value change, highlight change)

The framework guarantee ensures that capture enter/exit
always repaints immediately, even if the widget's
on_capture_enter/on_capture_leave forgets to request it.

**Implementation location:** After handle_engine_action
processes ENTER_WIDGET or RELEASE_CAPTURE, the framework
sets `continuous_frames_requested = true` in the
EventRouter. This is NOT the widget's responsibility for
mode transitions — only for internal state changes (value
changes, tab switches).

After Tab auto-capture chain (§3.7), continuous frames
are also requested by the framework.

After pointer-initiated capture (§3.1 pointer path),
continuous frames are requested.

The framework-owned focus animation (§12.4) also drives
continuous frames during the 80 ms alpha transitions.

---

## 16. Complete Invariant Index

From SPEC-HAL-140:
- INV-FOCUS-NO-AUTHORITY
- INV-FOCUS-STABILITY
- INV-CAPTURE-EXPLICIT-ONLY
- INV-CAPTURE-EXCLUSIVE
- INV-KEYBOARD-NO-AUTO-CAPTURE
- INV-ESCAPE-RELEASES-CAPTURE

From SPEC-HAL-176:
- INV-KBD-MODE-1: One mode active per domain
- INV-KBD-MODE-2: Transitions through actions only
- INV-KBD-MODE-3: Navigation never mutates state
- INV-KBD-MODE-4: Escape in Capture = release only
- INV-KBD-MODE-5: Escape in Navigation = pop scope
- INV-KBD-MODE-6: Click on capturable = enter Capture
- INV-KBD-MODE-7: `capture_eligible` is a configuration-based
  declaration. It MAY change with enabled/disabled state
  (e.g., `!self.state.disabled`). It MUST NOT change with
  transient interaction state (focus, hover, pressed,
  in_capture, popup_open, etc.).
- INV-KBD-MODE-8: Spatial nav reads paint rects
- INV-KBD-MODE-9: Mode persists across frames
- INV-KBD-MODE-10: hjkl only in Navigation layer

From SPEC-HAL-126:
- INV-F0: Focus singleton
- INV-F1: Traversal deterministic
- INV-F3: Structural authority (tree, not layout)
- INV-F7: No implicit wrap
- INV-F8: Scope traps Tab
- INV-F9: Scope entry focuses entry widget
- INV-F10: Exit scope only via Escape

From SPEC-HAL-089:
- Focus memory: window deactivation only
- ESC never writes focus memory

From this spec:
- INV-FC-2: Framework emits visible focus indicator in
  Navigation mode (§12.6)
- INV-FC-3: Framework emits visible capture indicator in
  Capture mode (§12.6)
- INV-FC-7: text_engine in on_capture_enter / on_capture_leave
- INV-FC-PAINT-OWNER: Focus / capture indicator paint is
  framework-owned (§12.6)
- INV-FC-WIDGET-GEOMETRY: Widgets express indicator target
  via `focus_indicator_geometry` (§12.6)
- INV-FC-NO-PARALLEL-STATE: No widget-local capture state
  (§12.6)
- INV-FC-WIDTHS: Theme constants govern indicator widths
  (§12.6)
- INV-FC-COLOR: Single color (`borders.focus`) for both
  states (§12.6)
- INV-FC-SINGLETON: One indicator per frame (§12.6)

---

## 17. Complete Prohibition Index

- FORBID-KBD-IMPLICIT-CAPTURE: No capture on focus entry
- FORBID-KBD-ESCAPE-SEMANTICS: No widget overrides Escape
- FORBID-KBD-MODE-BYPASS: No direct mode mutation
- FORBID-KBD-HEURISTIC-ROUTING: No heuristic key routing
- FORBID-KBD-NAV-MUTATION: No state mutation in Navigation
- FORBID-FC-DEFOCUS-ON-ESCAPE: Escape does not defocus
- FORBID-FC-FOCUS-MEMORY-ON-ESCAPE: Escape does not
  write or read focus memory
- FORBID-FC-INLINE-PAINT: No widget paints focus or
  capture indicators (§12.7)
- FORBID-FC-CONTROL-BORDER-CAPTURE: `Theme::control_border`
  retains only the unfocused/default branch (§12.7)
- FORBID-FC-WIDGET-FOCUS-ANIM: No widget manages its own
  focus alpha animation (§12.7)
- FORBID-FC-CUSTOM-INDICATOR-COLOR: No alternate color for
  the indicator (§12.7)

---

## 18. Integration with Action System (020A-D)

### 18.1 Target Architecture

When the full Action System is implemented, keyboard
authority integrates as follows:

**020C (Binding):** Input → ActionId. Context-agnostic.
`Enter → enter_widget` always, regardless of mode.
`Escape → release_capture` always. Mode does not affect
binding lookup.

**020B (Resolution):** ActionId → scope stack resolution.
- In Navigation mode: navigation actions (focus_left,
  enter_widget) resolve at Application Scope (020B §C.1
  level 5). No widget has a scope claim.
- In Capture mode: the captured widget is the topmost
  scope. Keys resolve through the widget's ActionProvider
  first. If unhandled, resolution falls through to
  Ancestors → Screen → App scope.

This naturally handles app-level shortcuts during Capture
(§2.4): Ctrl+S binds to ActionId::save at App scope.
The captured widget's ActionProvider doesn't handle
save → falls through → App scope handles it.

**020D (Execution):** Resolved action → execute.

**Escape as Hard binding (020C §F):** release_capture
is a Hard priority binding. No layer can override it.
This enforces FORBID-KBD-ESCAPE-SEMANTICS architecturally.

### 18.2 Current Implementation (Pragmatic)

The full 020B scope stack is not implemented. The current
code uses:

- `dispatch_engine_action` (app.rs): checks keyboard_mode,
  does direct binding lookup, calls handle_engine_action
- `handle_engine_action` (event_router.rs): directly
  processes engine actions (focus moves, enter_widget,
  release_capture)

This bypasses 020B resolution entirely. When the full
Action System lands:

1. dispatch_engine_action is replaced by the 020C→020B→020D
   pipeline
2. Mode-based gating is replaced by scope stack resolution
3. handle_engine_action is replaced by action executors
   registered at appropriate scope levels
4. Gap O (app-level shortcuts) is solved naturally by
   scope fallthrough — no special modifier-key handling
   needed

### 18.3 Migration Path

Until 020A-D lands, the current pragmatic implementation
is acceptable. It must maintain behavioral parity with the
target architecture: same actions fire, same resolution
order, same results. When 020A-D is implemented, the
migration is mechanical — replace the direct dispatch with
scope-stack resolution.
