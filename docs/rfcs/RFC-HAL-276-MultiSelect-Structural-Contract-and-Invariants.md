# RFC-HAL-276: **MultiSelect — Structural Contract and Invariants**

### *Multi-Item Dropdown Selection with Chip Display*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-HAL-199 (Popup, ComboBox, and Anchored Selection Controls)
* RFC-HAL-201 (ComboBox Widget — Resolver-Driven)
* RFC-HAL-206 (ComboBox Binding Invariants)

---

# 1. Purpose

Define the structural contract for a dropdown-style widget that allows selection of zero or more items from a list. Selected items display as removable chips in the trigger area. The popup list renders checkmarks on selected items.

---

# 2. Value Type

```rust
pub type MultiSelectValue = Vec<ItemId>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ItemId(pub u64);
```

### Invariants

**INV-276-V1: Stable Identity**
`ItemId` is user-assigned and stable. The widget references items by ID, never by display string or index.

**INV-276-V2: Order Preservation**
The selection vector preserves insertion order. Items appear in the chip display in the order they were selected.

**INV-276-V3: No Duplicates**
An `ItemId` appears at most once in the selection. Re-selecting an already-selected item deselects it (toggle).

---

# 3. Item Definition

```rust
pub struct MultiSelectItem {
    pub id: ItemId,
    pub label: String,
    pub icon: Option<IconSpec>,
    pub enabled: bool,
    pub group: Option<String>,
}
```

**INV-276-IT1: Label Required**
Every item MUST have a non-empty label.

**INV-276-IT2: Grouping**
Items with the same `group` string render under a shared group header in the popup list. Ungrouped items render before grouped items.

---

# 4. Widget State

```rust
pub struct MultiSelectState {
    /// Available items.
    items: Vec<MultiSelectItem>,
    /// Currently selected item IDs (ordered).
    selected: Vec<ItemId>,
    /// Popup is open.
    is_open: bool,
    /// Search/filter text (if search is enabled).
    filter_text: String,
    /// Whether inline search is enabled.
    search_enabled: bool,
    /// Maximum selectable items (None = unlimited).
    max_selections: Option<usize>,
}
```

---

# 5. Interaction Invariants

**INV-276-I1: Toggle Selection**
Clicking a list item toggles its selection state. Selected → deselected. Deselected → selected. Each toggle is a discrete commit (no pending/confirm step).

**INV-276-I2: Chip Removal**
Clicking the × button on a chip in the trigger area deselects that item. This emits a deselect action through `cx.update(...)` — it does NOT directly mutate state.

**INV-276-I3: Popup Stays Open**
The popup does NOT close on item toggle. It stays open for multiple selections. The popup closes on click-outside, Escape, or an explicit close action.

**INV-276-I4: Filter/Search**
If `search_enabled` is true, a text input at the top of the popup filters visible items by label substring match. The filter is case-insensitive. Clearing the filter shows all items.

**INV-276-I5: Keyboard**
In the popup list, Up/Down arrows move the highlight. Space/Enter toggles the highlighted item. Escape closes the popup.

**INV-276-I6: Max Selection Enforcement**
If `max_selections` is set and the limit is reached, unselected items become visually disabled and non-interactive until a deselection occurs.

---

# 6. Trigger Area Rendering

**INV-276-T1: Chip Display**
Selected items render as inline chips in the trigger area. Each chip shows the item label and a × removal button.

**INV-276-T2: Overflow**
When chips exceed the trigger width, the display truncates to a `+N more` label after the last fully visible chip. The full list is visible in the popup.

**INV-276-T3: Empty State**
When no items are selected, the trigger shows placeholder text (e.g., "Select items...").

**INV-276-T4: Activation**
Clicking the trigger area (not on a chip ×) opens the popup. If the popup is already open, it closes.

---

# 7. Popup List Rendering

**INV-276-P1: Checkmarks**
Selected items render with a checkmark icon to the left of the label. Unselected items have no checkmark (blank space preserved for alignment).

**INV-276-P2: Group Headers**
If items have `group` values, group headers render as non-interactive separators above their item group.

**INV-276-P3: Disabled Items**
Disabled items render muted and do not respond to interaction.

---

# 8. Layout

```rust
pub struct MultiSelectGeometry {
    pub trigger_height: f32,
    pub trigger_min_width: f32,
    pub chip_height: f32,
    pub chip_padding_x: f32,
    pub chip_gap: f32,
    pub chip_radius: f32,
    pub popup_max_height: f32,
    pub popup_padding: f32,
    pub radius: f32,
}
```

---

# 9. Acceptance Criteria

- Zero or more items selectable.
- Toggle semantics (click selected = deselect).
- Popup stays open across multiple toggles.
- Chip display with × removal in trigger area.
- Overflow renders as `+N more`.
- Filter/search narrows visible items.
- Checkmarks on selected items in popup.
- Max selection limit enforced visually.

---

# 10. Non-Goals

- Drag-to-reorder selected items.
- Async/remote item loading (handled by a resolver layer above this widget).
- Custom chip rendering (label + × only at this RFC level).
- Tree-structured items (flat list only).
