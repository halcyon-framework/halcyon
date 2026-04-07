# RFC-HAL-310: **GridView — Virtualized Card Grid**

### *Tile-Based Data Browser with Shared DataSource Contract*

**Author:** Daedalus
**Status:** Draft
**Depends on:** RFC-HAL-002 (Constitution), RFC-HAL-188 (DataSource),
RFC-HAL-086 (ScrollArea), RFC-HAL-135 (Selection)

---

# 1. Purpose

A virtualized grid of fixed-size cards for browsing data
collections. Consumer provides a `DataSource` (same trait as
ListView) and a `CardPainter` delegate that paints card
contents. GridView handles layout, virtualization, selection,
and keyboard navigation.

GridView is the visual complement to ListView. They share the
same `DataSource` and `OrderedSelectionState`. The consumer
switches between grid (visual scanning) and list (dense table)
views over the same data, with selection preserved.

---

# 2. What GridView Is NOT

- **Not FlowGrid.** FlowGrid is a CSS flex-wrap layout
  primitive. No virtualization, no identity, no selection, no
  keyboard nav. GridView is a data browsing widget.
- **Not a spreadsheet.** No cell editing, no column headers,
  no per-cell typing. GridView renders opaque cards.
- **Not a layout container.** Children are not widgets in the
  tree. Cards are painted by a delegate closure. This avoids
  the cost of creating/destroying widget tree nodes during
  virtualization — the same principle as ListView's text
  rendering.
- **Not an image gallery.** No async thumbnail loading built
  in. A consumer could implement async loading via the
  CardPainter, but that's consumer-side composition.

---

# 3. Architecture

```
GridView (container, owns config + selection + scroll state)
  └─ ScrollArea (vertical only, no horizontal scroll)
       └─ GridViewBody (paints visible card rows)
```

Same pattern as OrderBook: container + ScrollArea + body.
`Rc<RefCell<GridViewState>>` shares state between container
and body.

## 3.1 Tile Layout Model

Cards have fixed dimensions (`card_width × card_height`) set
by the consumer. Cards flow left-to-right, top-to-bottom.
Column count is computed from available width:

```
columns = floor((available_width + gap_x) / (card_width + gap_x))
columns = max(columns, 1)
```

Remaining horizontal space is distributed as padding (centered)
or left-aligned per config.

Row count:

```
rows = ceil(item_count / columns)
```

Total content height:

```
content_height = rows * (card_height + gap_y) - gap_y
```

## 3.2 Virtualization

Same principle as ListView: only visible card rows are
realized. A "card row" is a horizontal band of `columns`
cards.

```
first_visible_row = floor(scroll_offset_y / (card_height + gap_y))
last_visible_row = ceil((scroll_offset_y + viewport_height) / (card_height + gap_y))
```

Cards in rows outside `[first_visible_row, last_visible_row]`
are not painted. This gives constant rendering cost regardless
of item count.

## 3.3 DataSource Integration

GridView uses the FROZEN `DataSource` trait from
`tabular_view/data_adapter.rs`. The consumer implements
`DataSource` exactly once — the same implementation serves
both ListView and GridView.

GridView calls:
- `row_ids()` — gets the item sequence
- `read_cell(row_id, column_id)` — the CardPainter reads
  cell values for the card it's painting
- `drain_invalidation_events()` — triggers repaint on
  data changes

GridView does NOT use `TabularSubstrate`. It has no column
model, no column geometry engine, no header domain. The
virtualization is simpler: fixed-size tiles in a flow layout.

---

# 4. Data Model

```rust
pub struct GridViewConfig {
    /// Card width in logical pixels.
    pub card_width: f32,
    /// Card height in logical pixels.
    pub card_height: f32,
    /// Horizontal gap between cards. Default: 12.0.
    pub gap_x: f32,
    /// Vertical gap between card rows. Default: 12.0.
    pub gap_y: f32,
    /// Horizontal alignment when cards don't fill the row.
    pub alignment: GridAlignment,
    /// Card corner radius. Default: 4.0.
    pub card_radius: f32,
    /// Card background color. None = theme surfaces.content.
    pub card_background: Option<Color>,
    /// Card border color. None = theme borders.subtle.
    pub card_border: Option<Color>,
    /// Card border width. Default: 1.0.
    pub card_border_width: f32,
}

pub enum GridAlignment {
    /// Cards start from left edge, remaining space on right.
    Left,
    /// Cards centered horizontally, equal padding on sides.
    Center,
}

impl Default for GridViewConfig {
    fn default() -> Self {
        Self {
            card_width: 200.0,
            card_height: 140.0,
            gap_x: 12.0,
            gap_y: 12.0,
            alignment: GridAlignment::Left,
            card_radius: 4.0,
            card_background: None,
            card_border: None,
            card_border_width: 1.0,
        }
    }
}
```

---

# 5. CardPainter

GridView does not paint card internals. A consumer-provided
painter handles all card content:

```rust
pub trait CardPainter {
    /// Paint the contents of a single card.
    ///
    /// `rect` is the card's interior rect (after border/radius).
    /// `row_id` identifies the data row.
    /// `selected` is true if this card is in the selection set.
    /// `hovered` is true if the pointer is over this card.
    ///
    /// The painter reads data via the DataSource (passed as &dyn)
    /// and paints using the PaintContext's scene/text_engine.
    fn paint_card(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        selected: bool,
        hovered: bool,
    );
}
```

GridView paints the card chrome (background, border, selection
highlight, hover effect). The CardPainter paints the interior.
This separation means GridView handles all interaction visual
feedback without the painter needing to know about selection
or hover state.

### 5.1 Why Not a Closure?

A closure `Fn(&mut PaintContext, RectF, RowId, bool, bool)`
would work but can't hold references to the DataSource (borrow
conflict with GridView holding `&mut DataSource` for
invalidation draining). A trait object with a separate `paint`
call avoids this.

The consumer implements `CardPainter` on a struct that holds
an `Rc<RefCell<MyDataSource>>` or reads from a shared data
store. This is the same pattern as ListView's DataAdapter.

### 5.2 DataSource Access in CardPainter

The CardPainter accesses cell values through the DataSource.
GridView passes a `&dyn DataSource` reference to the painter
(read-only during paint — Constitution §4.7):

```rust
pub trait CardPainter {
    fn paint_card(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row_id: RowId,
        selected: bool,
        hovered: bool,
        data: &dyn DataSource,
    );
}
```

This gives the painter typed cell access without needing to
store a reference to the data source.

---

# 6. Consumer API

```rust
// Construction
let grid = GridView::new(data_source)
    .with_config(GridViewConfig {
        card_width: 220.0,
        card_height: 160.0,
        gap_x: 16.0,
        gap_y: 16.0,
        ..Default::default()
    })
    .with_card_painter(Box::new(MyCardPainter));

// Shared selection (for List ↔ Grid switching)
let selection = Rc::new(RefCell::new(OrderedSelectionState::new()));
let grid = grid.with_selection(selection.clone());
let list = list_view.with_selection(selection.clone());

// Events
let events = grid.take_events();
// GridViewEvent::ItemClicked(RowId)
// GridViewEvent::ItemDoubleClicked(RowId)
// GridViewEvent::SelectionChanged
```

## 6.1 List ↔ Grid Mode Switching

The consumer manages the mode enum and builds the appropriate
widget in `build()`:

```rust
match self.view_mode {
    ViewMode::Grid => {
        let grid = GridView::new(self.data_source.clone())
            .with_config(grid_config)
            .with_card_painter(Box::new(painter))
            .with_selection(self.selection.clone());
        cx.tree.add_child(root, Box::new(grid), None, 0);
    }
    ViewMode::List => {
        let list = ListView::new()
            .with_adapter(adapter)
            .with_columns(columns)
            .with_selection(self.selection.clone());
        cx.tree.add_child(root, Box::new(list), None, 0);
    }
}
```

Selection state is shared via `Rc<RefCell<OrderedSelectionState>>`.
Switching mode preserves selection. No framework coordination
needed — the consumer manages the shared state.

---

# 7. Selection

Reuses `OrderedSelectionState` from `src/core/ordered_selection/`.

- **Click** — select card. Clears previous selection (single mode).
- **Ctrl/Cmd + Click** — toggle card in selection (multi mode).
- **Shift + Click** — range select from anchor to clicked card.
  Range follows row-major order (left-to-right, top-to-bottom).
- **Arrow keys** — move cursor. Left/Right within row, Up/Down
  across rows. Selection follows cursor (or extends with Shift).
- **Home/End** — first/last item.
- **PageUp/PageDown** — scroll by viewport height.

Selection highlight: card border changes to
`theme.colors.accents.primary` or a filled overlay tint.
GridView paints this, not the CardPainter.

---

# 8. Keyboard Navigation

GridView must be `focusable() -> true`.

| Key | Action |
|-----|--------|
| ← | Move cursor left (previous item) |
| → | Move cursor right (next item) |
| ↑ | Move cursor up (same column, previous row) |
| ↓ | Move cursor down (same column, next row) |
| Home | Move to first item |
| End | Move to last item |
| PageUp | Scroll up by viewport height |
| PageDown | Scroll down by viewport height |
| Enter | Emit ItemActivated event |
| Space | Toggle selection on cursor item |
| Ctrl+A | Select all |

Cursor movement scrolls to keep the focused card visible
(same as ListView's scroll-into-view behavior).

---

# 9. Hover

Pointer hit-testing by grid position:

```
col = floor((pointer_x - left_padding) / (card_width + gap_x))
row = floor((pointer_y + scroll_offset) / (card_height + gap_y))
item_index = row * columns + col
```

Bounds check: `col < columns && item_index < item_count`.

Hovered card gets a subtle background tint
(`theme.colors.list.row_hover`) and the `hovered` flag is
passed to the CardPainter.

---

# 10. Policy

```rust
pub enum GridViewPolicy {
    /// Display only. No selection, no keyboard nav, no drag.
    DisplayOnly,
    /// Single selection. Click selects one card.
    SingleSelect,
    /// Multi selection. Ctrl/Shift click for multi-select.
    MultiSelect,
    /// Multi selection + drag-to-reorder.
    Reorderable,
}
```

Default: `SingleSelect`.

---

# 11. Rendering

## 11.1 GridView Container Paint

- Background: `theme.colors.surfaces.content`
- Delegates to ScrollArea → GridViewBody

## 11.2 GridViewBody Paint

For each visible card row:
1. Compute row Y from scroll offset
2. For each card in the row:
   a. Compute card rect (x, y, card_width, card_height)
   b. Paint card background (rounded rect, config color or theme)
   c. Paint card border (if configured)
   d. Paint selection highlight (if selected)
   e. Paint hover effect (if hovered)
   f. Call `CardPainter::paint_card()` with interior rect

## 11.3 Scroll

Vertical only. No horizontal scroll — column count adapts to
width. ScrollArea handles the mechanics. GridViewBody reports
content height.

---

# 12. Events

```rust
pub enum GridViewEvent {
    /// Single click on a card.
    ItemClicked(RowId),
    /// Double click on a card.
    ItemDoubleClicked(RowId),
    /// Enter key on focused card.
    ItemActivated(RowId),
    /// Selection set changed.
    SelectionChanged,
    /// Drag reorder completed (Reorderable policy only).
    /// Consumer must reorder their DataSource accordingly.
    ItemReordered {
        /// The item that was dragged.
        item: RowId,
        /// Insert before this item. None = drop at end.
        insert_before: Option<RowId>,
    },
}
```

Consumer polls via `grid.take_events()`.

---

# 12.1 Drag-to-Reorder

Enabled only in `Reorderable` policy mode. Implements the
canonical drag-reorder pattern: drag a card, other cards
animate aside to reveal the insertion gap, drop to commit.

## 12.1.1 Drag Initiation

- Pointer down on a card → start tracking
- Pointer moves > 5px from down position → drag begins
- The dragged card is "lifted": rendered as a ghost at elevated
  z-index, following the pointer with a slight offset

## 12.1.2 Ghost Card

During drag, the original card position shows an empty slot
(dim outline or transparent placeholder). The dragged card
renders at `LAYER_CONTENT + 10` following the pointer:

```rust
struct DragState {
    /// The item being dragged.
    source_row_id: RowId,
    /// Source position index in row_ids.
    source_index: usize,
    /// Current pointer position (logical pixels, relative to body).
    pointer: (f32, f32),
    /// Computed insertion index (before which item to insert).
    insert_index: usize,
}
```

The ghost card is painted by calling `CardPainter::paint_card()`
at the pointer-following position with a drop shadow and
slight scale-up (1.05×) for depth cue.

## 12.1.3 Gap Animation

As the pointer moves, GridViewBody computes the insertion
index from the pointer position:

```
target_col = floor((pointer_x - left_padding) / (card_width + gap_x))
target_row = floor((pointer_y + scroll_offset) / (card_height + gap_y))
insert_index = target_row * columns + target_col
insert_index = clamp(insert_index, 0, item_count)
```

Cards at and after `insert_index` shift by one position
(right, wrapping to next row). The shift is purely visual —
an offset applied during paint, not a layout change.

Each card maintains an `animated_offset: f32` that eases
toward 0.0 (no shift) or 1.0 (shifted by one card slot).
Easing: exponential decay in `update()`, same pattern as
PriceLevel display_y.

```rust
// In update(), for each card:
let target = if card_index >= insert_index && card_index != source_index {
    1.0  // shift right by one slot
} else {
    0.0  // no shift
};
let alpha = 1.0 - (-12.0 * dt).exp();
animated_offset += (target - animated_offset) * alpha;
```

During paint, each card's position is offset by
`animated_offset * (card_width + gap_x)` in the flow
direction. Cards wrap across rows naturally because the offset
is applied in linearized index space, then converted back to
(col, row) coordinates.

## 12.1.4 Drop

- Pointer up → commit reorder
- Emit `GridViewEvent::ItemReordered { item, insert_before }`
- Consumer receives the event, reorders their DataSource's
  `row_ids()`, emits `DataInvalidationEvent::BaseOrderReplaced`
- GridView drains the invalidation in the next `update()`,
  rebuilds its cached row list, and cards snap to final positions

## 12.1.5 Cancel

- Escape key or pointer leaves the widget → cancel drag
- Ghost card animates back to source position
- No event emitted

## 12.1.6 Auto-Scroll During Drag

When the pointer is within 40px of the top or bottom edge of
the viewport during drag, auto-scroll at a speed proportional
to proximity. Same pattern as proximity-scroll in other
widgets (RFC-HAL-268).

## 12.1.7 Multi-Item Drag

When multiple cards are selected and one of them is dragged,
all selected cards move as a group. The ghost shows a stacked
card count badge (e.g., "3" in a circle). The gap opens for
the group size, not a single card.

## 12.1.8 Constitutional Compliance

- **No layout mutation during drag.** Card offsets are
  computed in `update()` and applied during `paint()`. The
  layout pass sees the same fixed grid. Constitution §4.7.
- **No tree mutation during drag.** The ghost card is painted
  by the body, not added as a widget. Constitution §3.8.
- **Deferred mutation only.** The reorder is committed via
  an event to the consumer. The consumer mutates the DataSource
  between frames. Constitution §4.2.
- **No cross-widget references.** Drag state is owned by the
  GridViewBody. Constitution §3.1.

---

# 13. Invariants

**INV-310-0:** GridView uses the FROZEN `DataSource` trait.
No extensions, no wrappers, no modified contracts.

**INV-310-1:** Virtualized. Only visible card rows are
realized and painted. Off-screen cards cost zero rendering.

**INV-310-2:** Card dimensions are fixed per config. No
per-card variable sizing.

**INV-310-3:** Column count adapts to available width.
`columns = floor((width + gap) / (card_width + gap))`.

**INV-310-4:** Selection uses `OrderedSelectionState`. Same
instance can be shared with ListView for mode switching.

**INV-310-5:** CardPainter receives a read-only DataSource
reference during paint. No mutation during paint
(Constitution §4.7).

**INV-310-6:** GridView does NOT use TabularSubstrate. No
column model, no column geometry, no header domain.

**INV-310-7:** Drag reorder is visual-only during drag. Card
offsets computed in `update()`, applied in `paint()`. No layout
mutation, no tree mutation during drag. Constitution §4.7/§3.8.

**INV-310-8:** Reorder commits via event to consumer. GridView
never mutates DataSource.row_ids() directly. Consumer owns the
reorder, GridView projects it.

---

# 14. Forbidden Behaviors

**FORBID-310-0:** GridView must NOT create child widgets in
the tree for cards. Cards are painted by the delegate. Widget
tree cost must be constant regardless of item count.

**FORBID-310-1:** GridView must NOT horizontal scroll. Column
count adapts to width. If only 1 card fits, so be it.

**FORBID-310-2:** GridView must NOT mutate DataSource during
paint or layout. Invalidation events are drained in `update()`.

**FORBID-310-3:** GridView must NOT sort or filter data.
Consumer controls row order via DataSource.row_ids().

**FORBID-310-4:** GridView must NOT mutate DataSource row order
during drag. Reorder is committed via event after drop. The
consumer owns the mutation.

---

# 15. Acceptance Criteria

1. Renders fixed-size cards in a flow layout
2. Virtualizes: 10K items with 20 visible = 20 cards painted
3. Click selects a card
4. Ctrl/Shift click for multi-select
5. Arrow keys navigate the grid
6. Scroll to keep focused card visible
7. CardPainter receives correct RowId and selection state
8. Column count adapts when window resizes
9. Shared selection state transfers between GridView and ListView
10. DisplayOnly mode: no selection, no keyboard nav
11. Double-click emits ItemDoubleClicked
12. Enter emits ItemActivated
13. Hover highlights correct card
14. Reorderable: drag card → other cards animate aside
15. Reorderable: drop emits ItemReordered event
16. Reorderable: cancel (Escape) returns card to source
17. Reorderable: auto-scroll near edges during drag
18. Reorderable: multi-select drag shows group count badge

---

# 16. Implementation Phases

**Phase 1:** Static grid. GridView + ScrollArea + GridViewBody.
Fixed cards, no selection, no keyboard. CardPainter delegate.
Demo with mock data showing 100 cards.

**Phase 2:** Selection. Click, Ctrl+Click, Shift+Click.
Selection highlight. Policy enum. Shared
`OrderedSelectionState` with ListView demo.

**Phase 3:** Keyboard. Arrow navigation, Home/End, PageUp/
PageDown, Enter, Space. Scroll-into-view.

**Phase 4:** Polish. Hover effect, double-click, resize
adaptation, alignment modes.

**Phase 5:** Drag-to-reorder. Single item drag with ghost
card + gap animation. Drop emits ItemReordered. Cancel via
Escape. Auto-scroll near edges.

**Phase 6:** Multi-item drag. Selected group moves as unit.
Stacked badge count. Gap opens for group size.

---

# 17. Consistency Matrix (RFC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. GridView in tree. Cards are NOT tree nodes (delegate-painted). |
| B — Phase Separation | Preserved. Data drained in update(). Paint is pure. |
| C — ID-based Identity | Preserved. Items identified by RowId. |
| D — Pure Data | Preserved. DataSource is pure data. CardPainter is pure rendering. |
| E — GPU-First | Preserved. Renders via standard scene graph (push_rect, push_path, text). |
| F — Sovereignty | Preserved. No OS interaction. |

No permanent invariants weakened.

---

# 18. Relationship to Existing Code

| Component | Relationship |
|-----------|-------------|
| `DataSource` (RFC-188) | **Reused.** Exact same FROZEN trait. |
| `OrderedSelectionState` | **Reused.** Shared instance for List↔Grid. |
| `ScrollArea` (RFC-086) | **Reused.** Vertical scroll container. |
| `TabularSubstrate` | **NOT used.** No columns. |
| `FlowGrid` | **NOT related.** FlowGrid is layout; GridView is data browser. |
| `ListView` | **Peer.** Same DataSource, same selection. Different layout. |
