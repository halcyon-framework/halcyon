# SPEC-HAL-285: **Canvas Item Protocol — Positioned Elements on Infinite Canvas**

### *Generic Trait for Anything That Lives on a Canvas*

**Author:** JC
**Status:** Draft (Binding upon adoption)
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-284 (Infinite Canvas)

---

# 1. Purpose

Define the trait and storage model for items that live on an InfiniteCanvas. Nodes are one consumer, but so are annotations, frames, images, sticky notes, shapes, and any other positioned element.

This SPEC keeps the canvas generic — it doesn't know about nodes or wires. It knows about positioned, paintable, hit-testable items.

---

# 2. CanvasItem Trait

```rust
pub trait CanvasItem {
    /// Unique identifier.
    fn id(&self) -> u64;

    /// Position in world space (top-left corner).
    fn position(&self) -> WorldPoint;

    /// Set position (called during drag-move).
    fn set_position(&mut self, pos: WorldPoint);

    /// Size in world units.
    fn size(&self) -> (f64, f64);

    /// Bounding rect in world space.
    fn world_bounds(&self) -> WorldRect {
        let pos = self.position();
        let (w, h) = self.size();
        WorldRect { x: pos.x, y: pos.y, width: w, height: h }
    }

    /// Z-order for draw sorting. Higher = drawn later (on top).
    fn z_order(&self) -> i32;

    /// Set z-order.
    fn set_z_order(&mut self, z: i32);

    /// Paint this item. Coordinates are in world space;
    /// the canvas transform is already applied to the renderer.
    fn paint(&self, cx: &mut CanvasPaintContext);

    /// Hit test: does the given world point fall within this item?
    /// More precise than bounding box for non-rectangular items.
    fn hit_test(&self, world_point: WorldPoint) -> bool {
        self.world_bounds().contains(world_point)
    }

    /// Whether this item is currently selected.
    fn is_selected(&self) -> bool;
    fn set_selected(&mut self, selected: bool);

    /// Whether this item can be moved by dragging.
    fn is_movable(&self) -> bool { true }

    /// Whether this item can be deleted.
    fn is_deletable(&self) -> bool { true }

    /// Whether this item can be selected.
    fn is_selectable(&self) -> bool { true }

    /// Type name for debugging.
    fn item_type_name(&self) -> &'static str;
}
```

### WorldRect

```rust
#[derive(Debug, Clone, Copy)]
pub struct WorldRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl WorldRect {
    pub fn contains(&self, p: WorldPoint) -> bool {
        p.x >= self.x && p.x <= self.x + self.width
            && p.y >= self.y && p.y <= self.y + self.height
    }

    pub fn intersects(&self, other: &WorldRect) -> bool {
        self.x < other.x + other.width && self.x + self.width > other.x
            && self.y < other.y + other.height && self.y + self.height > other.y
    }
}
```

---

# 3. CanvasPaintContext

A wrapper that provides paint primitives in world-space coordinates. The canvas transform has already been applied — items paint as if world coordinates are screen coordinates.

```rust
pub struct CanvasPaintContext<'a> {
    pub scene: &'a mut SceneGraph,
    pub text_engine: &'a TextEngine,
    pub theme: &'a Theme,
    pub zoom: f64,           // current zoom for LOD decisions
    pub viewport: WorldRect, // visible world region for culling
}
```

**INV-285-PC1: LOD Access**
Items can read `cx.zoom` to make level-of-detail decisions: skip text at low zoom, simplify shapes, reduce detail.

**INV-285-PC2: Viewport Awareness**
Items can read `cx.viewport` to skip painting sub-elements outside the visible region (useful for large items that partially overlap the viewport).

---

# 4. CanvasItemList

Typed storage for canvas items. The canvas owns this; consumers populate it.

```rust
pub struct CanvasItemList {
    items: Vec<Box<dyn CanvasItem>>,
    /// Spatial index for fast hit-testing and viewport culling (optional optimization).
    dirty: bool,
}

impl CanvasItemList {
    pub fn add(&mut self, item: Box<dyn CanvasItem>);
    pub fn remove(&mut self, id: u64) -> Option<Box<dyn CanvasItem>>;
    pub fn get(&self, id: u64) -> Option<&dyn CanvasItem>;
    pub fn get_mut(&mut self, id: u64) -> Option<&mut dyn CanvasItem>;
    pub fn iter(&self) -> impl Iterator<Item = &dyn CanvasItem>;
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut dyn CanvasItem>;

    /// Items in draw order (sorted by z_order).
    pub fn in_draw_order(&self) -> Vec<&dyn CanvasItem>;

    /// Items whose bounds intersect the given world rect.
    pub fn in_region(&self, region: &WorldRect) -> Vec<&dyn CanvasItem>;

    /// Hit test: topmost item at the given world point (reverse z-order).
    pub fn hit_test(&self, point: WorldPoint) -> Option<u64>;

    /// All selected items.
    pub fn selected(&self) -> Vec<u64>;

    /// Clear all selections.
    pub fn deselect_all(&mut self);

    /// Select items intersecting a world rect (rubber band).
    pub fn select_in_region(&mut self, region: &WorldRect);

    /// Move all selected items by a world-space delta.
    pub fn move_selected(&mut self, dx: f64, dy: f64);

    /// Delete all selected items. Returns removed items.
    pub fn delete_selected(&mut self) -> Vec<Box<dyn CanvasItem>>;

    /// Bounding box of all items (for zoom-to-fit).
    pub fn world_bounds(&self) -> Option<WorldRect>;
}
```

### Invariants

**INV-285-IL1: ID Uniqueness**
Item IDs must be unique within a CanvasItemList. Adding an item with a duplicate ID is a panic (debug) or no-op (release).

**INV-285-IL2: Draw Order**
Items are drawn in ascending `z_order`. Items with equal `z_order` are drawn in insertion order.

**INV-285-IL3: Hit Test Order**
Hit testing checks items in REVERSE draw order (topmost first). The first item whose `hit_test` returns true is the hit target.

---

# 5. Selection Model

**INV-285-S1: Single Click**
Click on an item → deselect all others, select this item.

**INV-285-S2: Shift+Click**
Shift+click → toggle this item's selection without affecting others.

**INV-285-S3: Ctrl+Click**
Same as Shift+click (platform convention).

**INV-285-S4: Rubber Band**
Drag on empty space → selection rectangle. On release, select all items intersecting the rectangle (additive if Shift held, replace otherwise).

**INV-285-S5: Select All**
Ctrl+A → select all selectable items.

**INV-285-S6: Selection Callback**
`on_selection_change(selected_ids: &[u64])` fires when selection changes.

---

# 6. Item Operations

**INV-285-O1: Move**
Drag a selected item → move all selected items by the same delta. Grid snapping applies if enabled on the canvas.

**INV-285-O2: Delete**
Delete key → remove all selected deletable items. Fire `on_items_deleted(ids)`.

**INV-285-O3: Duplicate**
Ctrl+D → duplicate all selected items with a world-space offset. Fire `on_items_duplicated(old_ids, new_ids)`.

**INV-285-O4: Z-Order**
Bring to Front / Send to Back operations adjust `z_order` of selected items.

---

# 7. Acceptance Criteria

- Items can be added, removed, selected, moved, deleted
- Hit testing returns the topmost item at a world point
- Rubber band selection selects all intersecting items
- Multi-select with Shift+click works
- Move selected items moves all selected items together
- Draw order respects z_order
- Viewport culling: only items in view are painted
- Zoom-to-fit calculates correct bounds from all items

---

# 8. Non-Goals

- Specific item types (nodes, wires, frames — defined in later SPECs)
- Undo/redo (Graph Model SPEC-293 handles this)
- Serialization (items are runtime objects; persistence is application-level)
- Collision detection between items (items can overlap freely)
