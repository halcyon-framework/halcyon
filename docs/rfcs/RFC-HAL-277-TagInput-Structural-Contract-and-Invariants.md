# RFC-HAL-277: **DEPRECATED — Absorbed into RFC-HAL-276A**

### ~~Free-Form Tag/Chip Input Widget~~

**Author:** Daedalus
**Status:** DEPRECATED
**Superseded by:** RFC-HAL-276 Amendment A (Tag Creation Mode)

---

# Deprecation Notice

This RFC has been retired. All TagInput capability is now specified in
**RFC-HAL-276A (Tag Creation Mode)**, which extends MultiSelect with a
policy-controlled tag creation mode.

The rationale: MultiSelect and TagInput share the chip substrate (display,
layout, × removal, ordering, max limits, capture model, keyboard routing).
The only difference is the input source — predefined list vs. free-form text.
Real-world use cases overwhelmingly require the hybrid ("select from known
options OR type a new one"). Maintaining separate widgets forces duplication
of the shared infrastructure and requires a third widget for the hybrid case.

## Migration

| RFC-277 Concept | RFC-276A Equivalent |
|-----------------|---------------------|
| `TagInput::new()` | `MultiSelect::new().with_tag_creation(TagCreationMode::FreeFormOnly)` |
| `TagValue = Vec<String>` | `Vec<TagEntry>` where all entries are `TagEntry::Custom(String)` |
| `trigger_keys` | `MultiSelect::with_trigger_keys(TagTriggerKeys { ... })` |
| `validator` | `MultiSelect::with_tag_validator(fn)` |
| `allow_duplicates` | `MultiSelect::with_allow_duplicate_tags(bool)` |
| `max_tags` | `MultiSelect::with_max_selections(usize)` |
| Backspace removes last tag | Same behavior via INV-276A-CR7 |
| Paste splitting | Same behavior via INV-276A-CR8 |
| Hybrid (select + create) | `MultiSelect::new().with_items(items).with_tag_creation(TagCreationMode::SuggestOrCreate)` |

## Original RFC Text

The original RFC-277 text is preserved below for historical reference only.
It is not binding.

---

*[Original RFC-277 content follows unchanged for archive purposes]*

# RFC-HAL-277: **TagInput — Structural Contract and Invariants**

### *Free-Form Tag/Chip Input Widget*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)

---

# 1. Purpose

Define the structural contract for a free-form input that produces an ordered list of string tags. The user types a value and presses a trigger key to create a tag. Existing tags display inline with a remove button. There is no predefined list — values are free-form text.

This is distinct from MultiSelect (RFC-276) which selects from a known item set. TagInput creates new values.

---

# 2. Value Type

```rust
pub type TagValue = Vec<String>;
```

### Invariants

**INV-277-V1: Ordered**
Tags preserve insertion order. New tags append to the end.

**INV-277-V2: No Duplicates (Default)**
By default, duplicate tag strings are rejected. A `allow_duplicates: bool` flag overrides this.

**INV-277-V3: String Identity**
Tags are identified by their string value (case-sensitive by default). No separate ID type.

---

# 3. Widget State

```rust
pub struct TagInputState {
    /// Current tag list.
    tags: Vec<String>,
    /// Text currently in the input field (uncommitted).
    input_text: String,
    /// Whether duplicates are allowed.
    allow_duplicates: bool,
    /// Keys that trigger tag creation.
    trigger_keys: TagTriggerKeys,
    /// Optional validation function.
    validator: Option<fn(&str) -> bool>,
    /// Maximum number of tags (None = unlimited).
    max_tags: Option<usize>,
}

pub struct TagTriggerKeys {
    pub enter: bool,
    pub comma: bool,
    pub tab: bool,
}
```

---

# 4. Tag Creation Invariants

**INV-277-C1: Explicit Trigger Only**
A tag is created only when the user presses a trigger key (Enter, comma, or Tab — configurable). No auto-creation on blur, focus loss, or timeout. Per RFC-HAL-002 §4.11 and RFC-HAL-136: commits are explicit.

**INV-277-C2: Whitespace Trimming**
Input text is trimmed of leading/trailing whitespace before tag creation. Empty strings after trimming are silently ignored (no tag created).

**INV-277-C3: Validation**
If a `validator` is set, the trimmed input is passed to it before tag creation. If validation fails, the tag is NOT created and the input text is visually flagged (e.g., error border color) but NOT cleared — the user can correct and retry.

**INV-277-C4: Duplicate Rejection**
If `allow_duplicates` is false and the trimmed input matches an existing tag (case-sensitive), the tag is NOT created. The existing matching tag is visually flashed to indicate the duplicate.

**INV-277-C5: Max Tag Enforcement**
If `max_tags` is set and the limit is reached, the input field becomes disabled (no new tags can be typed). Removing a tag re-enables input.

**INV-277-C6: Input Cleared on Success**
After a tag is successfully created, the input field text is cleared.

---

# 5. Tag Removal Invariants

**INV-277-R1: × Button Removal**
Each tag chip has a × button. Clicking it removes the tag. Removal emits through `cx.update(...)`.

**INV-277-R2: Backspace Removal**
When the input field is empty and the user presses Backspace, the last tag is removed. Only one tag per Backspace press. This is a convenience shortcut, not a batch operation.

**INV-277-R3: No Undo**
Tag removal is immediate and final within the widget. Application-level undo is the consumer's responsibility.

---

# 6. Interaction Invariants

**INV-277-I1: Focus Model**
The widget behaves as a single focusable unit. Tab into the widget focuses the input field. Tab out of the widget moves focus to the next widget (unless Tab is a trigger key, in which case Tab creates a tag and focus stays).

**INV-277-I2: Chip Click**
Clicking a tag chip itself (not the ×) does nothing by default. Future extension: edit-in-place.

**INV-277-I3: Paste**
Pasting text containing trigger delimiters (e.g., commas) splits the pasted text into multiple tags. Each segment is trimmed and validated independently.

---

# 7. Rendering

**INV-277-P1: Inline Layout**
Tags render as inline chips, wrapping to the next line when the widget width is exceeded. The input field occupies the remaining space on the last line.

**INV-277-P2: Chip Appearance**
Each chip: rounded rect background (`surfaces.level2`), label text (`typography.primary`), × button (`icons.muted`). Hover on × changes to `icons.primary`.

**INV-277-P3: Input Field**
The input field has no visible border of its own — the outer widget border contains everything. Placeholder text shows when no input text and no tags.

**INV-277-P4: Validation Error**
When validation fails, the widget border changes to `semantic.error` and the input text remains for correction.

---

# 8. Layout

```rust
pub struct TagInputGeometry {
    pub min_height: f32,
    pub max_height: f32,
    pub chip_height: f32,
    pub chip_padding_x: f32,
    pub chip_gap: f32,
    pub chip_radius: f32,
    pub input_min_width: f32,
    pub padding: f32,
    pub radius: f32,
}
```

**INV-277-L1: Vertical Growth**
The widget grows vertically as tags wrap. `min_height` and `max_height` constrain the range. If `max_height` is exceeded, the widget scrolls internally.

---

# 9. Acceptance Criteria

- Tags created only on explicit trigger key press.
- Trimming and duplicate rejection before creation.
- Validation visually flags invalid input without clearing.
- Backspace on empty input removes last tag.
- Paste with delimiters creates multiple tags.
- × button removes individual tags.
- Inline wrapping layout.
- Max tag limit disables input when reached.

---

# 10. Non-Goals

- Autocomplete/suggestions (that's ComboBox territory — RFC-201).
- Drag-to-reorder tags.
- Rich tag content (icon, color per tag).
- Tag categories or grouping.
