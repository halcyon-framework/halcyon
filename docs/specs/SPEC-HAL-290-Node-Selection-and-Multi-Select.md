# SPEC-HAL-290: **Node Selection and Multi-Select**

### *Single, Multi, and Rubber-Band Selection for Canvas Items*

**Author:** JC
**Status:** Draft (Binding upon adoption)
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-284 (Infinite Canvas)
* SPEC-HAL-285 (Canvas Item Protocol)

---

# 1. Purpose

Define the selection model and bulk operations for items on the infinite canvas. Selection is the gateway to all manipulation — move, delete, duplicate, copy/paste, align, group.

Note: The CanvasItemList (SPEC-285) provides the selection storage. This SPEC defines the interaction rules and bulk operations built on top.

---

# 2. Selection Modes

**INV-290-S1: Single Select**
Left-click on an item → deselect all, select this item.

**INV-290-S2: Additive Select**
Shift+click on an item → toggle its selection without affecting others.

**INV-290-S3: Ctrl+Click**
Same as Shift+click (platform-standard alternative).

**INV-290-S4: Rubber Band**
Left-click drag on empty canvas → draw selection rectangle. On release:
- Without Shift: replace selection with items intersecting the rectangle
- With Shift: add intersecting items to existing selection

**INV-290-S5: Select All**
Ctrl+A → select all selectable items. Fires `on_selection_change`.

**INV-290-S6: Deselect All**
Click on empty canvas (no drag) → deselect all. Escape while no drag active → deselect all.

---

# 3. Rubber Band Rendering

**INV-290-RB1: Visual**
Selection rectangle renders as a semi-transparent `accents.primary` fill (15% opacity) with a 1px `accents.primary` border. Renders above all items (z = max).

**INV-290-RB2: Coordinates**
The rubber band operates in screen space but the intersection test uses world-space bounds. The rectangle is defined by the drag start point and the current cursor position, both converted to world coordinates.

**INV-290-RB3: Live Preview**
During drag, items that would be selected highlight immediately (before release). This gives the user feedback about what will be selected.

---

# 4. Bulk Operations

### Move

**INV-290-M1: Drag Selected**
Drag any selected item → all selected items move by the same world-space delta.

**INV-290-M2: Grid Snap**
If canvas grid snapping is enabled, the primary drag target snaps to grid. All other selected items maintain their relative offsets.

**INV-290-M3: Arrow Key Nudge**
Arrow keys (in capture mode) → nudge all selected items by 1 grid unit (or 1 pixel if no grid). Shift+Arrow → nudge by 10 units.

### Delete

**INV-290-D1: Delete Key**
Delete or Backspace → remove all selected deletable items. Wires connected to deleted nodes are also removed.

**INV-290-D2: Cascade Delete**
When a node is deleted, all wires connected to any of its ports are automatically removed.

### Duplicate

**INV-290-DUP1: Ctrl+D**
Duplicate all selected items. New items are placed at a world-space offset (e.g., +20, +20 from originals). Internal connections between duplicated nodes are preserved. Connections to non-duplicated nodes are NOT copied.

**INV-290-DUP2: Selection Transfer**
After duplication, the selection moves to the new copies (originals are deselected).

### Copy/Paste

**INV-290-CP1: Ctrl+C**
Copy selected items to an internal clipboard (not OS clipboard — the graph structure doesn't serialize to plain text naturally).

**INV-290-CP2: Ctrl+V**
Paste from internal clipboard at the cursor position (or viewport center if cursor outside). Same duplication rules as Ctrl+D.

**INV-290-CP3: Ctrl+X**
Cut = copy + delete.

### Alignment (Future Extension)

**INV-290-A1: Align Left/Right/Top/Bottom/Center**
Future: align selected items to a shared edge or center. Not required for v1.

---

# 5. Selection Callbacks

```rust
on_selection_change: Option<Box<dyn FnMut(&[u64])>>,
on_items_moved: Option<Box<dyn FnMut(&[u64], f64, f64)>>,  // ids, dx, dy
on_items_deleted: Option<Box<dyn FnMut(&[u64])>>,
on_items_duplicated: Option<Box<dyn FnMut(&[(u64, u64)])>>,  // (old_id, new_id) pairs
```

---

# 6. Acceptance Criteria

- Single click selects one item, deselects others
- Shift+click toggles selection additively
- Rubber band selects all intersecting items
- Rubber band shows live preview during drag
- Drag selected items moves all together with grid snap
- Delete removes selected items and their connected wires
- Ctrl+D duplicates with offset, preserving internal connections
- Ctrl+A selects all
- Escape deselects all
- Arrow keys nudge selected items

---

# 7. Non-Goals

- Lasso selection (freeform polygon instead of rectangle — future)
- Alignment tools (future extension)
- Grouping into visual containers (SPEC-292 handles frames)
