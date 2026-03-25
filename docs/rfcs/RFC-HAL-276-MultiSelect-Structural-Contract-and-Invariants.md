# RFC-HAL-276 v2: **TagInput — Multi-Value Selection and Tag Creation Widget**

### *Unified Specification: Selection, Filtering, Ghost Completion, Custom Tags*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Version:** 2 — consolidates RFC-HAL-276, 276A, 276C
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)
* RFC-HAL-199 (Popup & Anchored Selection Controls)

**Supersedes:** RFC-HAL-276 v1, RFC-HAL-276A, RFC-HAL-276B, RFC-HAL-276C, RFC-HAL-277

---

# 1. Purpose

TagInput is the multi-value selection widget. It is the counterpart to ComboBox
(single-value). It selects zero or more items from a predefined list, AND/OR
accepts custom user-created tags, depending on policy.

Use cases: filters, permissions, category assignment, tag selection, feature
toggles, role assignment, email recipients, GitHub labels, Jira tags.

---

# 2. Architectural Decision: New Widget, Not ComboBox Mode

ComboBox is single-select. TagInput differs in every dimension:

| Aspect | ComboBox | TagInput |
|--------|----------|----------|
| Selection | One item | Zero to many |
| Display (closed) | Single text value | Chips / count / summary |
| Popup click | Selects + closes | Toggles + stays open |
| Commit | Implicit on select | Explicit close or Enter |
| Enter key | Commits highlighted | Toggles highlighted |

---

# 3. Composition Architecture

**INV-276-ARCH1: No Text Reimplementation**

TagInput MUST NOT reimplement text editing. No manual caret rendering, no
manual text shaping for input, no manual cursor tracking. The framework's
TextField handles all text editing.

**INV-276-ARCH2: Composition Pattern**

TagInput owns the visual shell (border, background, the full control rect).
Inside that rect:
- **Chips** are rendered directly by TagInput (simple painted shapes with
  hit regions for × removal). Chips are NOT child widgets.
- **Embedded TextField** (borderless, background-transparent) occupies the
  remaining rect after chips. TagInput calls `self.inline_input.paint(cx,
  remaining_rect, &[])` and gets caret, selection, text scroll, undo for
  free.

This is the ComboBox pattern (line 761: `self.text_field.paint(cx,
text_rect, &[])`) extended with a variable left inset from chips.

**INV-276-ARCH3: Rect Handoff**

Every paint frame, TagInput computes `chip_x` (X position after last chip).
The TextField gets `RectF::new(chip_x, rect.y, remaining_width, rect.height)`.
As chips are added/removed, the TextField's rect shifts. The TextField
doesn't know or care.

**INV-276-ARCH4: Event Delegation**

Keyboard events are handled by TagInput first. TagInput intercepts keys it
owns (Enter, Down, Up, Backspace-on-empty, Escape). All other keys
(characters, Home/End, Left/Right, Delete) are forwarded to
`self.inline_input.handle_event(cx, event, phase)`. Text events are forwarded
to the inline input, then `refilter_from_input()` is called.

---

# 4. Data Model

```rust
pub struct TagItem {
    pub id: u64,
    pub label: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagEntry {
    Item(u64),
    Custom(String),
}
```

**INV-276-D1: External Item List**
Items provided via `set_items(Vec<TagItem>)`. Widget does not generate items.

**INV-276-D2: Selection Is a Set**
Selection is `HashSet<TagEntry>`. No duplicates within the same variant.

**INV-276-D3: Working Selection**
Working selection diverges from committed during popup open. Escape reverts.
Close/Enter/Tab commits.

**INV-276-D4: Selection Order**
Parallel `Vec<TagEntry>` preserves insertion order for chip display.

**INV-276-D5: Disabled Items**
`enabled: false` items are visible but not toggleable. If previously selected,
they remain selected but cannot be deselected through the UI.

---

# 5. Tag Creation Mode

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagCreationMode {
    #[default]
    SelectOnly,    // Select from predefined items only
    FreeFormOnly,  // Custom tags only, no popup, no predefined list
    Hybrid,        // Select from list + create custom tags
}
```

**INV-276-TC1: Mode Behavior Matrix**

| Mode | Popup on capture | Type-to-filter | Ghost completion | Enter (no match) | Inline input |
|------|-----------------|----------------|------------------|-----------------|-------------|
| SelectOnly | Yes | Yes | Yes | No-op | Yes (filter) |
| FreeFormOnly | No | N/A | No | Create tag | Yes (create) |
| Hybrid | Yes | Yes | Yes | Create tag | Yes (both) |

---

# 6. Interaction Policy

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagInputPolicy {
    #[default]
    Full,        // All interactions: popup, toggle, chip ×, filter
    ToggleOnly,  // Popup + toggle only, no chip ×, no filter
    Locked,      // Display only, no interaction, chips without ×
    ReadOnly,    // Plain text display, not focusable
}
```

**INV-276-POL1:** Full — all interactions active.
**INV-276-POL2:** ToggleOnly — popup + toggle, no filter, no chip ×.
**INV-276-POL3:** Locked — visual chips, no interaction.
**INV-276-POL4:** ReadOnly — plain text, not focusable.

---

# 7. Display Modes (Closed State)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagDisplayMode {
    #[default]
    Chips,       // Tag chips with × buttons
    CountBadge,  // "N selected"
    Summary,     // "Tag A, Tag B + 2 more"
}
```

**INV-276-CH1:** Chips flow left-to-right. Overflow: "+N more" badge.
**INV-276-CH2:** Chip × deselects immediately (direct commit, no popup).
**INV-276-CH3:** Empty + not captured → placeholder text.

---

# 8. Unified Input Model

**INV-276-UI1: One Input, One Popup, Zero Zones**

There is ONE text input field (embedded TextField) positioned after chips.
It simultaneously: accepts typed text, filters the popup, shows ghost
completion, and creates custom tags on commit.

The popup is a dumb filtered list. No input elements. No zones. No mode
switching.

**INV-276-UI2: On Capture Enter**

1. `inline_input` receives `on_capture_enter()` — caret appears
2. Popup opens (SelectOnly, Hybrid) or stays closed (FreeFormOnly)
3. All items shown (no filter yet), first enabled item pre-highlighted
4. User can immediately type or use arrow keys

**INV-276-UI3: Keyboard Routing**

| Input | Action |
|-------|--------|
| Character keys | Insert into inline input → popup filters live → ghost recomputed |
| Down arrow | Highlight next item (opens popup if closed, for Hybrid) |
| Up arrow | Highlight prev item (opens popup if closed, for Hybrid) |
| Enter (highlighted item) | Toggle item. Clear input. Refilter. Stay open. |
| Enter (no highlight, non-empty, Hybrid/FreeFormOnly) | Create custom tag. Clear input. Refilter. Stay open. |
| Enter (no highlight, non-empty, SelectOnly) | No-op. |
| Enter (empty, no highlight) | Close popup. Commit. Release capture. |
| Backspace (non-empty) | Delete character. Refilter. |
| Backspace (empty) | No-op. Tags removed via × only. |
| Escape (non-empty input) | Clear input. Refilter. Stay open. |
| Escape (empty) | Close popup. Release capture. |
| Tab | Close popup. Commit. Release capture. Move focus. |
| Space | Insert space character. NOT toggle. |
| Home / End / Left / Right | Cursor movement in inline input. |

**INV-276-UI4: Pointer Routing**

| Input | Action |
|-------|--------|
| Click chip × | Remove from committed set directly |
| Click control area | Enter capture (if not captured) |
| Click popup item | Toggle item. Preserve filter + highlight. Stay open. |
| Click outside | Close popup. Commit. Release capture. |
| Scroll in popup | Scroll item list |
| Hover popup item | Update highlight + recompute ghost |

---

# 9. Ghost Completion

**INV-276-GH1: Prefix Match**

When inline input text is a case-insensitive prefix of the highlighted item's
label, a ghost suffix renders after typed text in `typography.muted` color.
Visual only — never mutates input text.

Example: type "Ru" → highlighted "Rust" → ghost "st" in muted after "Ru".

**INV-276-GH2: Enter with Ghost**

Enter when ghost exists → toggles the highlighted item (properly-cased label
is what gets selected, not the user's typed text).

**INV-276-GH3: No Match Signal**

When input text doesn't prefix-match any item:
- No ghost shown
- Hybrid mode: control background changes to `accents.background` (signals
  "will create new tag")
- SelectOnly mode: no visual change (creation not available)

---

# 10. Tag Creation

**INV-276-CR1: Explicit Trigger Only**

Tags created only on explicit action (Enter, configured trigger keys).
No auto-creation on blur, timeout, or focus loss. Per RFC-HAL-002 §4.11.

**INV-276-CR2: Whitespace Trimming**

Input trimmed before creation. Empty after trim → no tag.

**INV-276-CR3: Validation**

If `tag_validator` is set, trimmed input is validated before creation.
Failure → no tag created, input NOT cleared (user can correct).

**INV-276-CR4: Duplicate Rejection**

When `allow_duplicate_tags` is false (default) and trimmed input matches
existing Custom tag, creation rejected.

**INV-276-CR5: Immediate Commit**

Every toggle and every custom tag creation immediately syncs both
`working_set/working_order` AND `committed_set/committed_order`.
`on_change` fires on every toggle/create. There is no deferred commit.
The working/committed split exists only as an implementation detail —
both sets are always identical after any mutation.

**INV-276-CR6: Input Cleared on Success**

After successful tag creation, inline input cleared.

**INV-276-CR7: Backspace Safety**

Backspace on empty input is a no-op. Tags are removed exclusively via
the × button on chips. This prevents accidental destruction of
intentional selections.

---

# 11. Trigger Key Configuration

```rust
#[derive(Debug, Clone, Copy)]
pub struct TagTriggerKeys {
    pub enter: bool,   // default: true
    pub comma: bool,   // default: false
    pub tab: bool,     // default: false
}
```

**INV-276-TK1: Enter Dual Purpose (Hybrid)**

Highlighted item exists → toggle it. No highlight + non-empty input →
case-insensitive exact match check → if match, toggle; if no match, create.
Empty input → close popup.

**INV-276-TK2: Tab Trigger**

When `tab: true`, Tab creates tag (non-empty input) and stays in widget.
When `tab: false`, Tab commits and moves focus.

---

# 12. Escape Cascade

| State | Action |
|-------|--------|
| Input has text | Clear input. Refilter. Stay open. |
| Input empty, popup open | Close popup. Release capture. |
| Input empty, popup closed | Release capture. |

Two Escapes worst-case: clear → close.

---

# 13. Commit Semantics

**INV-276-C1: Immediate Commit**

Every explicit user action (Enter toggle, Enter create, click toggle,
chip × remove) immediately updates both working and committed sets and
fires `on_change`. There is no deferred batch commit.

**INV-276-C2: Working Set Is Shadow Copy**

`open_popup` clones committed → working. Both sets stay in sync through
immediate commit on every mutation. The working set exists so that
`paint` can reference a consistent selection during popup-open rendering.

**INV-276-C3: Escape Does Not Revert**

Escape closes the popup. Since all toggles/creates were already committed,
there is nothing to revert. The user's selections are preserved.

**INV-276-C4: on_change Fires Per Action**

`on_change` fires on every toggle and every custom tag creation, not
only on popup close. Applications receive real-time selection updates.

---

# 14. Caret and Animation

**INV-276-AN1:** `needs_animation()` returns true when `in_capture` is true.
Caret must blink whenever the widget is captured.

**INV-276-AN2:** The engine's `animation_needed` recheck must run AFTER event
routing to catch state changes from the current frame.

**INV-276-AN3:** The empty-text caret MUST render via the text pipeline
(`draw_with_backgrounds` with an empty text run + caret background span),
not via the rect pipeline (`push_rect`). This is required because host
widgets (TagInput, ComboBox) paint their background via the path pipeline,
which renders after the rect pipeline. A rect-pipeline caret would be
buried under the path-pipeline background regardless of z_index.

**INV-276-AN4:** TagInput MUST forward `reset_caret_blink_on_activity`
to its inline_input on every intercepted key event (Enter, Down, Up,
Backspace, etc.). Without this, the caret blink timer free-runs and
the caret may land on "invisible" during navigation.

---

# 15. Rendering

**INV-276-R1:** Control: rounded rect background + border. Chips + embedded
TextField inside. Affordance (▼) on right edge (hidden for FreeFormOnly).

**INV-276-R2:** Three-state border via `Theme::control_border(focused, captured)`.
Color-only signaling. No width changes.

**INV-276-R3:** Popup: overlay below control. Item rows with checkbox + label.
Scrollbar when needed. "No matches" row when filter yields zero results.
No filter field inside popup.

**INV-276-R4:** Ghost completion: separate text run after the TextField's text,
positioned at `chip_x + text_padding + input_text_width`, in muted color.

**INV-276-R5:** Control background changes to `accents.background` when
Hybrid mode, input non-empty, and no items match the filter. This signals
"will create a new custom tag" without changing text color.

---

# 16. Theme Geometry

```rust
pub struct TagInputGeometry {
    pub chip_height: f32,
    pub chip_padding_x: f32,
    pub chip_gap: f32,
    pub chip_radius: f32,
    pub chip_close_size: f32,
    pub popup_max_visible_rows: usize,
    pub popup_padding: f32,
    pub radius: f32,
}
```

---

# 17. Widget State

```rust
pub struct TagInput {
    id: WidgetInternalId,
    items: Vec<TagItem>,
    committed_set: HashSet<TagEntry>,
    committed_order: Vec<TagEntry>,
    working_set: HashSet<TagEntry>,
    working_order: Vec<TagEntry>,
    filtered_ids: Vec<u64>,
    popup_open: bool,
    highlighted_index: Option<usize>,
    popup_scroll_row: usize,
    display_mode: TagDisplayMode,
    policy: TagInputPolicy,
    max_selections: Option<usize>,
    placeholder: String,
    focused: bool,
    in_capture: bool,
    tag_creation_mode: TagCreationMode,
    trigger_keys: TagTriggerKeys,
    tag_validator: Option<fn(&str) -> bool>,
    allow_duplicate_tags: bool,
    on_change: Option<Box<dyn FnMut(&[TagEntry])>>,
    control_height: f32,
    last_layout_width: f32,
    affordance_width: f32,
    scrollbar_v: ScrollbarV,
    chip_rects: Cell<Vec<ChipRect>>,
    inline_input: TextField,           // embedded, borderless
    ghost_completion: Option<String>,   // visual only
}
```

---

# 18. Builder API

```rust
TagInput::new()
    .with_items(items)
    .with_selection(&[id1, id2])
    .with_display_mode(TagDisplayMode::Chips)
    .with_policy(TagInputPolicy::Full)
    .with_tag_creation(TagCreationMode::Hybrid)
    .with_max_selections(5)
    .with_placeholder("Select or type...")
    .with_trigger_keys(TagTriggerKeys { enter: true, comma: true, tab: false })
    .with_tag_validator(|s| s.len() >= 2)
    .on_change(|tags: &[TagEntry]| { ... })
```

---

# 19. Acceptance Criteria

1. Click → popup opens, caret visible in control area after chips
2. Type → popup filters in real-time, ghost completion appears
3. Down/Up → navigate filtered list, ghost updates
4. Enter (highlighted) → toggle item, clear input, stay open
5. Enter (no match, Hybrid) → create custom tag chip, clear input
6. Enter (empty) → close popup, commit
7. Escape (text) → clear text, refilter, stay open
8. Escape (empty) → close, release capture (no revert — already committed)
9. Backspace (empty) → no-op (tags removed via × only)
10. Chip × → remove immediately
11. Click popup item → toggle, popup stays open
12. Ghost renders correctly-cased suffix in muted color
13. Hybrid no-match → control background changes
14. FreeFormOnly → no popup, inline input only
15. SelectOnly → no tag creation, filter only
16. Caret blinks continuously when captured
17. No manual text/caret rendering — TextField handles all text

---

# 20. Non-Goals (Future Work)

- Drag-to-reorder chips
- Hierarchical items
- Async item loading
- Multi-column popup
- Icons per item
- Group headers (deferred — simple sorted list for now)
- Select All / Clear All buttons
- Paste splitting with trigger delimiters
- Validation error visual (border flash)
- Duplicate rejection visual (chip flash)

---

# 21. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. All state in TagInput. |
| B — Phase Separation | Preserved. Events → state; paint → render. |
| C — ID-based Identity | Preserved. TagEntry identity. |
| D — Pure Data | Preserved. All types pure data. |
| E — GPU-First | Preserved. No pipeline changes. |
| F — Sovereignty | Preserved. No OS dependencies. |

No permanent invariants weakened.
