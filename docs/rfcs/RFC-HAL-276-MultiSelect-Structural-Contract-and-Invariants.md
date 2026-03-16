# RFC-HAL-276: **MultiSelect — Multi-Value Selection Widget**

### *Toggle-Based Selection of Multiple Items from a Filterable List*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-136 (Transactional Selection and Explicit Commit Semantics)
* RFC-HAL-199 (Popup & Anchored Selection Controls)
* RFC-PM-006 (Rendering Pre-Flight Checklist)
* Existing: ComboBox (shared infrastructure patterns)

---

# 1. Purpose

Define a widget for selecting zero or more items from a list. The MultiSelect is the multi-value counterpart to ComboBox (single-value). It is a core form control needed for: filters, permissions, category assignment, tag selection, feature toggles, role assignment, and any "pick several from many" interaction.

This widget is also the foundation that TagInput (RFC-277) builds on — TagInput adds free-text tag creation on top of MultiSelect's selection model.

---

# 2. Architectural Decision: New Widget, Not ComboBox Mode

ComboBox is fundamentally single-select. Its commit model, display logic, and interaction flow all assume one selected value. MultiSelect differs in every dimension:

| Aspect | ComboBox | MultiSelect |
|--------|----------|-------------|
| Selection | One item | Zero to many |
| Display (closed) | Single text value | Tag chips / count badge |
| Popup click | Selects + closes | Toggles + stays open |
| Commit | Implicit on select | Explicit close or Enter |
| Keyboard Enter | Commits highlighted | Toggles highlighted |
| Display text | Committed item's label | "N selected" or chip list |

Shared infrastructure to reference (not duplicate): `OptionSnapshot` pattern, popup positioning, overlay paint approach, search/filter logic, scrollbar integration.

---

# 3. Data Model

```rust
/// Option item for MultiSelect.
#[derive(Debug, Clone)]
pub struct MultiSelectItem {
    pub id: u64,
    pub label: String,
    pub group: Option<String>,   // optional grouping header
    pub enabled: bool,           // disabled items visible but not toggleable
}

/// Selection state.
pub type SelectionSet = HashSet<u64>;
```

### Invariants

**INV-276-D1: External Item List**
Items are provided by the application via `set_items(Vec<MultiSelectItem>)`. The widget does not generate items.

**INV-276-D2: Selection Is a Set**
Selection is a `HashSet<u64>` of item IDs. No duplicates. An item ID appears at most once.

**INV-276-D3: Working Selection**
Like TimePicker's working value, the MultiSelect has a working selection that can diverge from the committed selection during editing. Escape reverts to committed. Close/Enter commits working → committed.

**INV-276-D4: Selection Order**
The committed selection also maintains insertion order via a parallel `Vec<u64>`. Chips display in the order items were selected.

**INV-276-D5: Disabled Items**
Disabled items (`enabled: false`) are visible in the list but cannot be toggled. They render muted. If a disabled item was previously selected, it remains selected but cannot be deselected through the UI.

---

# 4. Widget Architecture

```rust
pub struct MultiSelect {
    id: WidgetInternalId,
    /// All available items.
    items: Vec<MultiSelectItem>,
    /// Committed selection (set + ordered vec).
    committed_set: SelectionSet,
    committed_order: Vec<u64>,
    /// Working selection (diverges during popup open).
    working_set: SelectionSet,
    working_order: Vec<u64>,
    /// Search/filter state.
    filter_text: String,
    filtered_ids: Vec<u64>,   // item IDs matching current filter
    /// Popup state.
    popup_open: bool,
    highlighted_index: Option<usize>,  // index into filtered_ids
    popup_scroll_row: usize,
    /// Display mode.
    display_mode: MultiSelectDisplayMode,
    /// Interaction policy.
    policy: MultiSelectPolicy,
    /// Widget state.
    focused: bool,
    in_capture: bool,
    /// Limits.
    max_selections: Option<usize>,  // None = unlimited
    /// Callbacks.
    on_change: Option<Box<dyn FnMut(&[u64])>>,  // ordered selection
    /// Placeholder text.
    placeholder: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MultiSelectDisplayMode {
    #[default]
    Chips,       // show selected items as tag chips in the control
    CountBadge,  // show "N selected" text
    Summary,     // show first N labels + "+M more"
}
```

### Builders

```rust
MultiSelect::new()
    .with_items(items)
    .with_selection(&[id1, id2])
    .with_display_mode(MultiSelectDisplayMode::Chips)
    .with_policy(MultiSelectPolicy::Full)
    .with_max_selections(5)
    .with_placeholder("Select items...")
    .on_change(|ordered_ids| { ... })
```

---

# 5. Interaction Policy

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MultiSelectPolicy {
    /// Full interaction: open popup, toggle items, remove chips, filter, Select All/Clear All.
    #[default]
    Full,
    /// Toggle only: popup opens, items toggle, but NO chip removal, NO filter, NO Select All.
    /// Useful for constrained selection (e.g., choose exactly N from a fixed set).
    ToggleOnly,
    /// Locked: display selection with chips but no × buttons, no popup, no interaction.
    /// The selection is externally controlled. Visual indicator (dimmed affordance).
    Locked,
    /// ReadOnly: display selection as text (no chips, no affordance). Not capture-eligible.
    ReadOnly,
}
```

### Policy Invariants

**INV-276-POL1: Full**
All interactions active: popup open, toggle, chip ×, filter, keyboard, Select All / Clear All. Default.

**INV-276-POL2: ToggleOnly**
Popup opens and items can be toggled. Filter field is hidden. Chip × removal is disabled. Select All / Clear All hidden. Useful when the application wants the user to consider each item individually.

**INV-276-POL3: Locked**
Chips render without × buttons. Clicking the control does nothing. Not capture-eligible. Affordance (▼) renders dimmed. The application controls the selection programmatically. Visually distinct from ReadOnly — the user sees chips (implying "these are set, not by you").

**INV-276-POL4: ReadOnly**
Renders as plain text (comma-separated labels or count badge). No chips, no affordance, no border change on focus. Not focusable. Pure display.

**INV-276-POL5: Policy Is Construction-Time**
Set via `.with_policy(MultiSelectPolicy::Full)`. Can be changed at runtime via `set_policy()`, but the widget resets its interaction state (closes popup, clears filter) on policy change.

---

# 6. Display (Closed State)

### Chips Mode (Default)

```
┌─────────────────────────────────────────┐
│ [Tag A ×] [Tag B ×] [Tag C ×]   ▼     │
└─────────────────────────────────────────┘
```

**INV-276-CH1: Chip Layout**
Chips flow left-to-right. Each chip shows the item label + a × close button. Chip height: theme-derived. Chip background: `surfaces.level2`. Chip text: `typography.primary`. Chip ×: `typography.muted`, brightens on hover.

**INV-276-CH2: Chip Remove**
Clicking × on a chip deselects the item immediately (direct commit, no popup needed). Fires `on_change`.

**INV-276-CH3: Overflow**
Chips that don't fit in the control width: show as many as fit + a "+N more" badge at the end.

**INV-276-CH4: Empty State**
No items selected → show placeholder text in `typography.muted`.

### Count Badge Mode

```
┌─────────────────────────────────────────┐
│ 3 selected                         ▼   │
└─────────────────────────────────────────┘
```

### Summary Mode

```
┌─────────────────────────────────────────┐
│ Tag A, Tag B + 2 more              ▼   │
└─────────────────────────────────────────┘
```

---

# 7. Popup (Open State)

```
┌─────────────────────────────────────────┐
│ [Tag A ×] [Tag B ×]              ▼     │
├─────────────────────────────────────────┤
│ 🔍 [ filter...                       ] │
├─────────────────────────────────────────┤
│  Select All          Clear All         │
├─────────────────────────────────────────┤
│ ☑ Tag A                                │
│ ☑ Tag B                                │
│ ☐ Tag C                                │
│ ▸ Tag D                     ← highlighted│
│ ☐ Tag E                                │
│ ── Group Header ──                     │
│ ☐ Tag F  (disabled)                    │
└─────────────────────────────────────────┘
```

**INV-276-P1: Toggle, Don't Close**
Clicking an item TOGGLES its selection. Popup stays open.

**INV-276-P2: Checkbox Visual**
Each row: checkbox indicator (☑/☐) + item label. Checkbox matches existing Checkbox widget visual style but is painted inline (not a child widget).

**INV-276-P3: Filter**
Search field at the top filters items by label. Fuzzy matching. Filter does NOT affect selection state — items can be selected even if currently filtered out.

**INV-276-P4: Group Headers**
Items sharing the same `group` value render under a non-interactive header row.

**INV-276-P5: Select All / Clear All**
Shown when item count exceeds 10. "Select All" selects all enabled, visible (filtered) items. "Clear All" deselects all.

**INV-276-P6: Popup Close**
Popup closes on: click outside, Escape, Enter, Tab away. Close commits working → committed (except Escape which reverts).

**INV-276-P7: Max Selections**
When limit reached, unchecked items render disabled. Checked items remain uncheckable.

---

# 8. Interaction

### Focus & Capture

**INV-276-I1: Capture Model**
Two-tier. Click, Enter, Space, or `i` (RFC-176 ENTER_WIDGET) opens popup and enters Capture mode. The widget maintains two internal zones: **List** (default) and **Filter**. Escape behavior depends on the active zone (see INV-276-I3).

**INV-276-I2: Click Opens Popup**
Click on control area (not on chip ×) → open popup, enter List zone.

**INV-276-I3: Internal Zones**
While captured (popup open), the widget routes keyboard events based on the active zone:

| Zone | Purpose | Entered via | Exited via |
|------|---------|-------------|------------|
| **List** | Navigate and toggle items | Popup open (default), Escape from Filter | Escape → release capture |
| **Filter** | Type to narrow items | `f` from List zone | Escape → return to List zone |

The active zone determines keyboard routing. Only one zone is active at a time. The zone indicator is implicit: caret visible = Filter active, no caret = List active.

**INV-276-I4: Zone Transition Rules**
- Popup opens → active zone is List
- `f` pressed in List zone (Full policy only) → active zone becomes Filter. If filter already has text, select-all so typing replaces it.
- Escape pressed in Filter zone → active zone becomes List. Filter text is preserved. Capture is NOT released.
- Escape pressed in List zone → commit, close popup, release capture.
- Up/Down pressed in Filter zone → implicit zone switch to List (convenience shortcut).
- Enter pressed in either zone → commit, close popup, release capture.
- Tab pressed in either zone → commit, close popup, release capture, propagate Tab.

**INV-276-I5: Framework Dependency — on_capture_escape**
The framework (app.rs) currently intercepts Escape during Capture mode before the widget sees it. MultiSelect requires a Widget trait method `on_capture_escape(&mut self, cx) -> bool` that the framework calls first. If the widget returns `true`, capture continues. If `false`, the framework releases capture normally. This is a Type B extending amendment to RFC-HAL-176 (INV-176-ESC-1).

### Keyboard — List Zone (Popup Open, List Active)

**INV-276-K1: Up/Down**
Navigate highlight. Skip group headers. Skip disabled items.

**INV-276-K2: Space**
Toggle selection of highlighted item.

**INV-276-K3: Enter**
Commit working → committed. Close popup. Release capture.

**INV-276-K4: Escape**
Commit working → committed. Close popup. Release capture. (Widget returns `false` from `on_capture_escape`.)

**INV-276-K5: `f` Key**
Switch to Filter zone. If filter field already has text, select-all the existing text. Only available when policy is Full.

**INV-276-K6: Tab**
Commit and close. Release capture. Propagate Tab to next sibling.

**INV-276-K7: Typing (non-`f` characters)**
No-op in List zone. Characters do not reach the filter field. The user must explicitly press `f` to enter Filter zone.

### Keyboard — Filter Zone (Popup Open, Filter Active)

**INV-276-K8: All Typing**
Characters go to embedded TextField. Filter narrows visible items in real time.

**INV-276-K9: Backspace**
Deletes filter text characters. When filter is empty, Backspace is a no-op. Backspace NEVER removes tags/chips.

**INV-276-K10: Escape**
Return to List zone. Capture is NOT released. Filter text is preserved. (Widget returns `true` from `on_capture_escape`.)

**INV-276-K11: Up/Down**
Implicit zone switch: return to List zone AND move highlight. Convenience shortcut — user doesn't need to press Escape first.

**INV-276-K12: Space**
When filter has text: insert space character into filter. When filter is empty: toggle highlighted item (same as List zone behavior).

**INV-276-K13: Enter**
Commit working → committed. Close popup. Release capture. Same as List zone.

**INV-276-K14: Tab**
Commit, close, release capture, propagate Tab. Same as List zone.

**INV-276-K15: Left/Right Arrows**
Move cursor within filter text. Do NOT navigate the item list.

### Keyboard — Popup Closed

**INV-276-K16: Enter/Space/`i`**
Open popup. Enter capture. Active zone = List.

**INV-276-K17: Tab/Shift+Tab**
Move focus to next/prev sibling widget. Do NOT open popup.

---

# 9. Commit Semantics

**INV-276-C1: Working Selection**
Opening popup clones `committed → working`. All toggles modify `working`.

**INV-276-C2: Commit on Close**
Close (Enter, click outside, Tab) → `working → committed`. `on_change` fires only if the set actually changed.

**INV-276-C3: Revert on Escape**
Escape → discard working, restore committed, close.

**INV-276-C4: Chip Remove Is Immediate**
Clicking × bypasses working/committed split. Directly modifies committed. Fires `on_change`.

---

# 10. Rendering

**INV-276-R1: Pipeline Safety**
Control area: `push_rect` for background/border/chips. Popup: overlay pass per RFC-PM-006 Rule 5. Text via `push_text_with_backgrounds`.

**INV-276-R2: Three-State Border (Color-Only Signaling)**
Border width is always 1px. State is signaled by color only, using `Theme::control_border(focused, captured)`:
- Unfocused: `borders.default` (gray)
- Focused (navigation mode): `borders.focus` (slate blue)
- Captured (popup open): `focus_ring.capture_color` (orange)
No shadow rings. No width changes. Color IS the indicator.

**INV-276-R3: Dropdown Affordance**
▼ triangle at right edge. Same as ComboBox.

**INV-276-R4: Popup**
Anchored below control. Scrollable. Same overlay approach as ComboBox.

---

# 11. Theme Geometry

```rust
pub struct MultiSelectGeometry {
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

# 12. Acceptance Criteria

- Open popup, click items to toggle checkboxes, popup stays open
- Close popup → selection committed, `on_change` fires if changed
- Escape from List zone → commits and releases capture
- Escape from Filter zone → returns to List zone, stays captured
- `f` in List zone → enters Filter zone, select-all if text exists
- Up/Down in Filter zone → switches to List zone + navigates
- Chips display in closed state with × remove buttons (insertion order)
- × on chip deselects immediately without popup
- Filter field narrows visible items without affecting selection
- Keyboard: Space toggles (List) or inserts space (Filter with text)
- Group headers render but are not selectable
- Max selections: unchecked items dim when limit reached
- Count badge and summary display modes work
- Three-state border: color-only signaling via Theme::control_border()
- `i` key enters capture (RFC-176 ENTER_WIDGET)

---

# 13. Non-Goals

- Free-text tag creation (RFC-277 TagInput adds this)
- Drag-to-reorder selected items
- Hierarchical/tree-structured items (use TreeView for that)
- Async item loading (application pre-loads items)
- Multi-column popup
- Icons per item (future extension)
