# RFC-HAL-276 Amendment C: **Unified Input Model**

### *Single Input Field with Type-to-Filter and Ghost Completion*

**Author:** Daedalus
**Status:** Draft Amendment to RFC-HAL-276
**Amendment Type:** C (Structural) per RFC-HAL-002A
**Depends on:**

* RFC-HAL-276 (TagInput — Tag Selection Widget)
* RFC-HAL-276A (Tag Creation Mode — Types and Value Model)
* RFC-HAL-002 (Constitution & Architectural Invariants)

**Supersedes:** RFC-HAL-276A §14–§18 behavioral model,
RFC-HAL-276B entirely (Inline/List/Filter zone model)

---

# 1. Problem

RFC-276B split TagInput into three independent zones (Inline, List, Filter)
with a separate filter field inside the popup. This is unintuitive:

- Users don't understand why they need to press `f` to start filtering
- The popup's "Type to filter..." field is a second input that confuses
- Creating tags requires being in the "right zone"
- The mental model is three different widgets duct-taped together

The correct model is the **ComboBox pattern extended to multi-value**:
one input field that does everything.

---

# 2. Design: One Input, One Popup, Zero Zones

### §14C.1 The Model

There is ONE text input field built into the TagInput control, positioned
after the committed chips. This input field simultaneously:

- Accepts typed text (caret, editing, selection)
- Filters the popup list in real-time
- Shows ghost completion from the best-matching item
- Creates custom tags on commit (if policy allows)

The popup is a **dumb filtered list**. It shows items matching the input text.
It has no input field of its own. No zones. No mode switching.

### §14C.2 On Capture Enter

1. `popup_open = true` (for SelectOnly and Hybrid)
2. Caret appears in the inline input (after chips)
3. Popup shows all items (no filter yet)
4. First enabled item is pre-highlighted

The user can immediately start typing OR use arrow keys to navigate.

### §14C.3 Keyboard Routing

| Input | Action |
|-------|--------|
| Character keys | Insert into inline input → popup filters live → ghost recomputed |
| Down arrow | Highlight next item in filtered popup |
| Up arrow | Highlight prev item in filtered popup |
| Enter (highlighted item exists) | Toggle highlighted item. Clear input. Refilter to full list. Stay open. |
| Enter (no highlight, input non-empty, Hybrid) | Create `TagEntry::Custom` from input. Clear input. Refilter. Stay open. |
| Enter (no highlight, input non-empty, SelectOnly) | No-op (beep/flash — cannot create). |
| Enter (input empty, no highlight) | Close popup. Commit. Release capture. |
| Backspace (input non-empty) | Delete character. Refilter. |
| Backspace (input empty) | Remove last committed chip. |
| Escape (input non-empty) | Clear input text. Refilter to full list. Stay open. |
| Escape (input empty) | Close popup. Revert working → committed. Release capture. |
| Tab | Close popup. Commit. Release capture. Move focus. |
| Space | Insert space character into input. NOT toggle. |
| Home / End | Cursor movement in inline input. |

### §14C.4 Pointer Routing

| Input | Action |
|-------|--------|
| Click on chip × | Remove chip from committed set |
| Click on control area | Enter capture (if not captured). If captured, no-op. |
| Click on popup item | Toggle that item. Clear input. Refilter. Stay open. |
| Click outside popup + control | Close popup. Commit. Release capture. |
| Scroll in popup | Scroll popup list |
| Hover on popup item | Highlight that item |

### §14C.5 Ghost Completion (from ComboBox)

While the user types, if the input text is a case-insensitive prefix of the
highlighted item's label, a **ghost suffix** renders after the typed text in
muted color. This is visual only — not part of the actual input text.

Example: user types "Ru" → highlighted item is "Rust" → ghost shows "st" in
muted color after "Ru".

When the user presses Enter and a ghost completion exists, the highlighted
item is toggled (the properly-cased label is what gets selected, not the
user's typed text).

If the input text does NOT prefix-match any item:
- No ghost completion shown
- In Hybrid mode: input text color changes to indicate "will create new tag"
  (use `accents.primary` or a distinct color vs normal `typography.primary`)
- In SelectOnly mode: input text shows normally (creation not available)

### §14C.6 Filtering

Every keystroke updates the filtered item list:

```rust
fn refilter_from_input(&mut self) {
    let query = self.inline_input.text().to_lowercase();
    self.filtered_ids = if query.is_empty() {
        self.items.iter().map(|i| i.id).collect()
    } else {
        self.items.iter()
            .filter(|i| i.label.to_lowercase().contains(&query))
            .map(|i| i.id)
            .collect()
    };
    // Reset highlight to first enabled match
    self.highlighted_index = None;
    for (i, &id) in self.filtered_ids.iter().enumerate() {
        if let Some(item) = self.items.iter().find(|it| it.id == id) {
            if item.enabled {
                self.highlighted_index = Some(i);
                break;
            }
        }
    }
    // Recompute ghost completion
    self.recompute_ghost();
    // Clamp scroll
    let max = self.max_scroll_row();
    if self.popup_scroll_row > max { self.popup_scroll_row = max; }
}
```

### §14C.7 Ghost Computation

```rust
fn recompute_ghost(&mut self) {
    let query = self.inline_input.text();
    if query.is_empty() {
        self.ghost_completion = None;
        return;
    }
    if let Some(idx) = self.highlighted_index {
        if idx < self.filtered_ids.len() {
            let id = self.filtered_ids[idx];
            let label = self.label_for_id(id);
            if label.to_lowercase().starts_with(&query.to_lowercase()) {
                let suffix: String = label.chars().skip(query.chars().count()).collect();
                self.ghost_completion = if suffix.is_empty() { None } else { Some(suffix) };
                return;
            }
        }
    }
    self.ghost_completion = None;
}
```

### §14C.8 Enter Commit Logic

```rust
fn handle_enter(&mut self) {
    let input_text = self.inline_input.text().trim().to_string();

    if let Some(idx) = self.highlighted_index {
        // Highlighted item exists → toggle it
        if idx < self.filtered_ids.len() {
            let id = self.filtered_ids[idx];
            self.toggle_item(id);
        }
        self.inline_input.clear_document();
        self.refilter_from_input();
    } else if !input_text.is_empty() {
        // No highlight — check for case-insensitive exact match
        let exact_match = self.items.iter().find(|item| {
            item.label.eq_ignore_ascii_case(&input_text) && item.enabled
        });
        if let Some(item) = exact_match {
            self.toggle_item(item.id);
            self.inline_input.clear_document();
            self.refilter_from_input();
        } else if self.tag_creation_mode == TagCreationMode::Hybrid {
            // No match → create custom tag
            self.try_create_tag();
            // try_create_tag clears input
            self.refilter_from_input();
        }
        // SelectOnly + no match → no-op
    } else {
        // Empty input, no highlight → close and commit
        self.close_popup_commit();
    }
}
```

---

# 3. Structural Changes

### §14C.9 `InternalZone` — Removed

The `InternalZone` enum is deleted. There is no zone concept. The widget
has exactly two states: popup open or popup closed.

When popup is closed and FreeFormOnly: the inline input is active without
a popup (existing FreeFormOnly behavior, unchanged).

### §14C.10 `filter_field` — Removed

The embedded `filter_field: TextField` is removed from `TagInput`. Only
`inline_input: TextField` exists. It serves all purposes: typing, filtering,
ghost completion base.

### §14C.11 Popup Rendering

The popup renders:
- Item rows (checkbox + label), filtered by inline input text
- Scrollbar (if needed)
- NO filter field row at the top

The filter row height constant (`FILTER_ROW_HEIGHT`) is no longer used for
popup layout. The popup height = `visible_rows * ROW_HEIGHT`.

### §14C.12 Paint — Inline Input

The inline input renders after chips in the main control area:
- Typed text in `typography.primary` color
- Ghost completion suffix in `typography.muted` color (after typed text)
- Blinking caret at cursor position
- When input text doesn't match any item AND mode is Hybrid:
  text color changes to `accents.primary` (signals "will create new tag")

If no chips and no input text: show placeholder in muted color.

---

# 4. Mode Behavior Summary

| Mode | Popup on capture | Type-to-filter | Ghost completion | Enter (no match) | Inline input |
|------|-----------------|----------------|------------------|-----------------|-------------|
| SelectOnly | Yes | Yes | Yes | No-op | Yes (filter only) |
| Hybrid | Yes | Yes | Yes | Create custom tag | Yes (filter + create) |
| FreeFormOnly | No | N/A | No | Create custom tag | Yes (create only) |

### §14C.13 SelectOnly Restoration

SelectOnly now works identically to ComboBox multi-value:
- Click → popup opens, caret in input
- Type to filter, arrow keys to navigate
- Enter to toggle highlighted item
- No `f` key required. No zones. No special mode switching.

This **restores** the intuitive behavior that was broken by the zone model.

---

# 5. TagCreationMode Simplification

```rust
pub enum TagCreationMode {
    #[default]
    SelectOnly,    // Filter + select from predefined items only
    Hybrid,        // Filter + select + create custom tags
    FreeFormOnly,  // Custom tags only, no popup
}
```

No rename needed — the enum variants are already correct.

---

# 6. Working vs Committed Selection

While the popup is open, item toggles operate on **working** state:
- Toggle via Enter or click → modifies `working_set` / `working_order`
- Custom tag creation (Hybrid) → adds to `working_set` / `working_order`
- Popup close (Enter on empty / Tab / click outside) → commit working → committed
- Escape on empty → revert working to committed

Chip × removal operates on **committed** state directly (popup may be closed).

Backspace-on-empty-input during popup: removes last entry from `working_order`.

---

# 7. Escape Cascade

| State | Action |
|-------|--------|
| Input has text | Clear input. Refilter to full list. Stay open. |
| Input empty, popup open | Close popup. Revert. Release capture. |

Two Escapes worst-case: clear text → close popup.

---

# 8. Caret Blinking

`needs_animation()` returns true when `in_capture` is true. The inline
input's caret must blink continuously whenever the widget is captured.

The engine's `animation_needed` check must run AFTER event routing (not
only before) to catch state changes from the current frame's events.

---

# 9. Invariants

### INV-276C-ONE-INPUT

There is exactly ONE text input in TagInput. No separate filter field.
The popup contains only item rows, no input elements.

### INV-276C-NO-ZONES

There is no zone concept. No `InternalZone` enum. No zone switching.
All keyboard input routes to the inline input or is handled as widget
commands (arrows, enter, escape).

### INV-276C-TYPE-TO-FILTER

Every character typed into the inline input triggers an immediate refilter
of the popup list. This is not optional or mode-dependent (except
FreeFormOnly which has no popup).

### INV-276C-GHOST

Ghost completion renders from the highlighted item when the input text
is a case-insensitive prefix. Visual only — never mutates input text.

### INV-276C-ENTER-TOGGLE-OR-CREATE

Enter with a highlighted item always toggles that item. Enter with no
highlight and non-empty input creates a custom tag (Hybrid only).
Enter with empty input closes the popup. No ambiguity.

### INV-276C-POPUP-IS-DUMB

The popup is a filtered display. It contains no input elements. It does
not own keyboard focus. It does not have zones. It renders items and
responds to pointer clicks and hover.

---

# 10. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. All state in TagInput. |
| B — Phase Separation | Preserved. Input in events, render in paint. |
| C — ID-based Identity | Preserved. TagEntry provides identity. |
| D — Pure Data | Preserved. All types are pure data. |
| E — GPU-First | Preserved. No rendering pipeline changes. |
| F — Sovereignty | Preserved. No OS dependencies. |

No permanent invariants weakened.
