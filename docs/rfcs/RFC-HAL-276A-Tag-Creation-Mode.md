# RFC-HAL-276 Amendment A: **Tag Creation Mode**

### *Absorbing RFC-HAL-277 (TagInput) into MultiSelect via Policy*

**Author:** Daedalus
**Status:** Draft Amendment to RFC-HAL-276
**Amendment Type:** B (Extending) per RFC-HAL-002A
**Depends on:**

* RFC-HAL-276 (MultiSelect — Multi-Value Selection Widget)
* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)

**Supersedes:** RFC-HAL-277 (TagInput — retired, absorbed here)

---

# 1. Purpose

RFC-HAL-277 defined a standalone TagInput widget for free-form tag creation.
RFC-HAL-276 defined MultiSelect for selecting from predefined items.

In practice, the real-world use case that dominates is the **hybrid**: select from
known options OR type a new one (GitHub labels, email recipients, Jira tags, Slack
channels). Maintaining separate widgets for "select from list" and "create new"
forces a third widget for the hybrid case, duplicating the chip substrate, layout,
hit-testing, keyboard model, and capture lifecycle.

This amendment unifies both into a single MultiSelect widget controlled by policy.
The chip display, × removal, ordering, max limits, and capture model are shared
infrastructure. The input source (predefined list, free-form text, or both) is
policy-controlled.

RFC-HAL-277 is retired. All TagInput capability is specified here.

---

# 2. Sections Added to RFC-HAL-276

The following sections are appended after §13 (Non-Goals).

---

## §14. Tag Creation Policy

### INV-276A-TC1: Creation Policy Enum

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TagCreationMode {
    /// No tag creation. Selection from predefined items only.
    /// This is the current MultiSelect behavior. Default.
    #[default]
    SelectOnly,

    /// Free-form tag creation only. No predefined item list, no popup.
    /// The text field is always visible inline after the last chip.
    /// Trigger key commits the typed text as a new tag.
    FreeFormOnly,

    /// Hybrid: filter predefined items AND create new tags.
    /// Typing filters the item list. If the user presses Enter and the
    /// input text doesn't match any existing item, a new tag is created.
    /// If it matches a highlighted item, that item is toggled.
    SuggestOrCreate,
}
```

### INV-276A-TC2: Builder API

```rust
MultiSelect::new()
    .with_tag_creation(TagCreationMode::SuggestOrCreate)
    .with_trigger_keys(TagTriggerKeys { enter: true, comma: true, tab: false })
    .with_tag_validator(|s| s.len() >= 2)
    .with_allow_duplicate_tags(false)
```

### INV-276A-TC3: Policy Interaction Matrix

| MultiSelectPolicy | TagCreationMode | Behavior |
|-------------------|-----------------|----------|
| Full | SelectOnly | Current behavior (select from list, filter, popup) |
| Full | FreeFormOnly | No popup. Inline text field. Trigger key creates tags. |
| Full | SuggestOrCreate | Popup filters items. Unmatched text creates new tag on trigger. |
| ToggleOnly | SelectOnly | Popup, toggle only, no filter, no creation |
| ToggleOnly | FreeFormOnly | **Invalid** — ToggleOnly requires items. Falls back to SelectOnly. |
| ToggleOnly | SuggestOrCreate | **Invalid** — ToggleOnly has no filter. Falls back to SelectOnly. |
| Locked | * | No interaction regardless of creation mode |
| ReadOnly | * | Display only regardless of creation mode |

### INV-276A-TC4: Creation Mode Is Construction-Time

Set via `.with_tag_creation(mode)`. Can be changed at runtime via
`set_tag_creation_mode()`, which resets interaction state (closes popup,
clears input text) on change.

---

## §15. Unified Value Model

### INV-276A-V1: Tag Value

To support both predefined items (identified by `u64` ID) and user-created tags
(identified by string), the selection model extends:

```rust
/// A selected tag — either from the predefined item list or user-created.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TagEntry {
    /// Selected from the predefined item list. Identified by item ID.
    Item(u64),
    /// User-created free-form tag. Identified by string value.
    Custom(String),
}
```

### INV-276A-V2: Selection Storage

The committed and working selection change from `HashSet<u64>` + `Vec<u64>` to
`HashSet<TagEntry>` + `Vec<TagEntry>`. The ordered vec preserves insertion order
for chip display.

### INV-276A-V3: Display Label Resolution

- `TagEntry::Item(id)` → label resolved from `items` list via `label_for_id(id)`
- `TagEntry::Custom(s)` → label is the string itself

### INV-276A-V4: Duplicate Detection Across Types

A `Custom("Foo")` and an `Item(id)` with label "Foo" are **not** considered
duplicates — they have different identities. The predefined item "Foo" and a
typed "Foo" are distinct entries. If the application wants typed text to resolve
to a predefined item, it should use `SuggestOrCreate` mode where Enter on a
highlighted match selects the item instead of creating a custom tag.

### INV-276A-V5: Callback Signature

The `on_change` callback receives the ordered `Vec<TagEntry>`:

```rust
.on_change(|tags: &[TagEntry]| { ... })
```

Applications that only use `SelectOnly` can downcast all entries to `Item(id)`.
Applications that only use `FreeFormOnly` can downcast all entries to
`Custom(String)`.

---

## §16. Tag Creation Invariants (from RFC-HAL-277)

These invariants apply when `TagCreationMode` is `FreeFormOnly` or
`SuggestOrCreate`.

### INV-276A-CR1: Explicit Trigger Only

A tag is created only when the user presses a configured trigger key (Enter,
comma, or Tab). No auto-creation on blur, focus loss, or timeout. Per
RFC-HAL-002 §4.11 and RFC-HAL-136: commits are explicit.

### INV-276A-CR2: Whitespace Trimming

Input text is trimmed of leading/trailing whitespace before tag creation. Empty
strings after trimming are silently ignored (no tag created).

### INV-276A-CR3: Validation

If a `tag_validator` is set, the trimmed input is passed to it before tag
creation. If validation fails, the tag is NOT created and the input text is
visually flagged (error border color) but NOT cleared — the user can correct
and retry.

### INV-276A-CR4: Duplicate Rejection

If `allow_duplicate_tags` is false (default) and the trimmed input matches an
existing `Custom` tag (case-sensitive), the tag is NOT created. The existing
matching tag chip is visually flashed.

### INV-276A-CR5: Max Tag Enforcement

When `max_selections` is set and the limit is reached, the text input becomes
disabled (no new tags can be typed or items selected). Removing a tag
re-enables input.

### INV-276A-CR6: Input Cleared on Success

After a tag is successfully created, the input field text is cleared.

### INV-276A-CR7: Backspace Removal

When the input field is empty and the user presses Backspace, the last tag
(whether `Item` or `Custom`) is removed. One tag per Backspace press.

### INV-276A-CR8: Paste Splitting

When `FreeFormOnly` or `SuggestOrCreate`: pasting text containing trigger
delimiters (e.g., commas if comma is a trigger key) splits the pasted text
into multiple tags. Each segment is trimmed and validated independently.

---

## §17. Trigger Key Configuration

```rust
#[derive(Debug, Clone, Copy)]
pub struct TagTriggerKeys {
    /// Enter key creates a tag (default: true).
    pub enter: bool,
    /// Comma key creates a tag (default: false).
    pub comma: bool,
    /// Tab key creates a tag (default: false).
    /// When true, Tab creates a tag instead of moving focus.
    pub tab: bool,
}

impl Default for TagTriggerKeys {
    fn default() -> Self {
        Self { enter: true, comma: false, tab: false }
    }
}
```

### INV-276A-TK1: Enter Dual Purpose (SuggestOrCreate)

In `SuggestOrCreate` mode, Enter has dual behavior:
- If a popup item is highlighted AND the filter text matches the highlighted
  item's label exactly (case-insensitive): **toggle the item** (select from list).
- Otherwise: **create a new Custom tag** from the input text.

This eliminates ambiguity: exact match → select; no match → create.

### INV-276A-TK2: Tab Trigger vs Focus

When `trigger_keys.tab` is true, Tab creates a tag (if input is non-empty) and
focus stays in the widget. When false, Tab commits and moves focus to the next
widget (existing behavior).

---

## §18. Text Input Field Behavior

### INV-276A-TF1: FreeFormOnly — Always Visible

When `TagCreationMode::FreeFormOnly`, the text input field is always visible
inline after the last chip. No popup exists. The field occupies remaining width
on the last chip row. If no remaining width, it wraps to a new line.

### INV-276A-TF2: SuggestOrCreate — Filter Doubles as Creation

When `TagCreationMode::SuggestOrCreate`, the existing filter TextField in the
popup serves dual purpose: it filters predefined items AND accepts free-form
input for tag creation. No separate text field needed.

### INV-276A-TF3: SelectOnly — No Text Input Changes

When `TagCreationMode::SelectOnly` (default), behavior is identical to current
MultiSelect. The filter field is filter-only. No tag creation capability.

---

## §19. Layout Changes

### INV-276A-L1: Inline Text Field (FreeFormOnly)

The widget grows vertically as chips + input field wrap. Minimum height
accommodates one row of chips + input. Maximum height is configurable
(`max_height`). If exceeded, internal vertical scroll.

### INV-276A-L2: No Layout Change (SelectOnly, SuggestOrCreate)

Current MultiSelect layout is unchanged for these modes. The popup handles
creation in SuggestOrCreate.

---

## §20. Widget State Additions

```rust
// Added to MultiSelect struct:

/// Tag creation mode.
tag_creation_mode: TagCreationMode,
/// Trigger keys for free-form tag creation.
trigger_keys: TagTriggerKeys,
/// Optional validation function for user-created tags.
tag_validator: Option<fn(&str) -> bool>,
/// Whether duplicate custom tags are allowed.
allow_duplicate_tags: bool,
/// Inline text field for FreeFormOnly mode (separate from filter_field).
inline_input: Option<TextField>,
/// Validation error state (true when last creation attempt failed validation).
validation_error: bool,
```

---

## §21. Migration Path

### Existing MultiSelect Users

No changes required. Default `TagCreationMode::SelectOnly` preserves all
existing behavior. The `committed_set: HashSet<u64>` and `committed_order: Vec<u64>`
internal representation changes to `HashSet<TagEntry>` and `Vec<TagEntry>`, but
the `on_change` callback signature changes. Existing callers must update from
`&[u64]` to `&[TagEntry]`.

Alternative: provide a convenience `on_change_ids(|ids: &[u64]|)` that filters
to `Item` entries only, preserving the old signature for pure-selection use cases.

### RFC-HAL-277 TagInput Users

TagInput was never implemented. No migration needed. All TagInput use cases are
served by `MultiSelect::new().with_tag_creation(TagCreationMode::FreeFormOnly)`.

---

## §22. Updated Acceptance Criteria

In addition to RFC-276 §12:

- `TagCreationMode::FreeFormOnly`: inline text field, Enter creates tag, chips display
- `TagCreationMode::SuggestOrCreate`: filter field doubles as creation, unmatched
  text creates tag, matched highlight toggles item
- Whitespace trimming before creation
- Validation visually flags invalid input without clearing
- Duplicate rejection flashes existing matching chip
- Backspace on empty input removes last tag
- Paste with trigger delimiters creates multiple tags
- Max tag limit disables input when reached
- `on_change` receives `&[TagEntry]` with both Item and Custom variants

---

## §23. Consistency Matrix (RFC-HAL-002A Required)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. All state in MultiSelect. |
| B — Phase Separation | Preserved. Tag creation during event handling only. |
| C — ID-based Identity | Preserved. TagEntry provides identity for both types. |
| D — Pure Data | Preserved. TagEntry, TagTriggerKeys are pure data. |
| E — GPU-First | Preserved. No rendering changes. |
| F — Sovereignty | Preserved. No OS dependencies. |

No permanent invariants weakened. This amendment extends RFC-276 with tag creation
capability, eliminating the need for a separate TagInput widget.
