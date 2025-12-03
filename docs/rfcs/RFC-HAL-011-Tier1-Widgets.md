**RFC-HAL-011: Halcyon — Tier-1 Built-In Widgets (Container, Row/Column, Panel, Label, Button, Spacer, Divider, ScrollArea)**
**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** First standard widgets that every Halcyon app—including Babylon—will rely on.
**Purpose:** Define exact behavior, API, layout rules, event model, and painting semantics for the minimal widget set that forms the backbone of all UI in Halcyon.

This RFC assumes the machinery from:

* RFC-HAL-003 (module layout)
* RFC-HAL-008 (layout)
* RFC-HAL-009 (event routing)
* RFC-HAL-005 (scene graph 2.0)
* RFC-HAL-007 (state model)
* RFC-HAL-010 (widget composition/tree)

---

# 1. Why These Widgets

These eight widgets form the **irreducible minimum** of a serious retained-mode UI toolkit:

1. **Container** — generic wrapper with padding/background.
2. **Row / Column** — flexbox-based linear layout.
3. **Panel** — bordered, titled, or plain panel.
4. **Label** — text.
5. **Button** — clickable control.
6. **Spacer** — flexible empty space.
7. **Divider** — thin line.
8. **ScrollArea** — scrolling container (vertical/horizontal).

Everything else—menus, dropdowns, tables, trees, chart overlays—builds on top of these primitives.

---

# 2. Common Rules for All Tier-1 Widgets

### 2.1 Layout Rules

All widgets must follow:

* **Constraints in → Size out**.
* Respect min/max constraints.
* Use `LayoutContext` for text metrics & theme.

### 2.2 Event Rules

* Default: ignore events unless explicitly interactive.
* Button & ScrollArea handle pointer events.
* Row/Column/Panel/Container do **not** intercept events (Bubble continues).

### 2.3 Painting Rules

* Use `SceneBuilder`.
* Respect theme colors and border radii.
* Must not allocate.
* Must not rely on global state.

---

# 3. Widget Specifications

---

# 3.1 **Container**

Generic wrapper for layout grouping & background.

### Structure:

```rust
pub struct Container {
    pub child: NodeId,
    pub padding: f32,
    pub background: Option<Color>,
    pub radius: f32,
}
```

### Layout:

1. Apply padding on all sides.
2. Layout child with reduced constraints.
3. Final size = child size + padding*2.

### Paint:

* If background exists, draw rounded rectangle with theme border if desired.
* Call child’s paint.

### Events:

* Does not intercept events.
* No capture.

---

# 3.2 **Row** (Horizontal Flex Layout)

### Structure:

```rust
pub struct Row {
    pub children: Vec<NodeId>,
    pub spacing: f32,
    pub align_vertical: AlignV,
}
```

### Layout Algorithm (flexbox-lite):

1. Query each child’s **intrinsic width**:

    * layout children with `Constraints::loose`.
2. Sum widths + spacing; clamp to constraints.
3. Position children left→right.
4. Align vertically based on `align_vertical`.

### Paint:

* Nothing of its own.
* Children paint in z-order.

### Events:

* Transparent.

### Notes:

* No wrapping.
* For full flexbox, RFC-HAL-008 extends this.

---

# 3.3 **Column** (Vertical Flex Layout)

Same as Row, but vertical:

### Structure:

```rust
pub struct Column {
    pub children: Vec<NodeId>,
    pub spacing: f32,
    pub align_horizontal: AlignH,
}
```

### Layout:

* Compute intrinsic heights.
* Sum heights + spacing.
* Align horizontally.

---

# 3.4 **Panel** (Framed / Bordered Container)

### Structure:

```rust
pub struct Panel {
    pub child: NodeId,
    pub margin: f32,
    pub padding: f32,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: f32,
    pub background: Color,
}
```

### Layout:

1. Apply margin (external to panel).
2. Layout child with inner constraints (minus padding).
3. Final size = child size + margin*2 + padding*2 + border_width*2.

### Paint:

* Draw background.
* Draw border.
* Paint child.

---

# 3.5 **Label**

### Structure:

```rust
pub struct Label {
    pub text: String,
    pub size: f32,
    pub color: Color,
}
```

### Layout:

1. Use `LayoutContext` text metrics → measure text.
2. Size = text width/height.

### Paint:

* Single `builder.text(...)` at rect.x/y + baseline.

### Events:

* None.

---

# 3.6 **Button**

Classic interactive control with hover/down states.

### Structure:

```rust
pub struct Button {
    pub child: NodeId,      // usually a Label
    pub padding: f32,
    pub state: ButtonState,
    pub on_click: Box<dyn Fn(&mut AppState)>,
}

pub enum ButtonState {
    Normal,
    Hovered,
    Pressed,
}
```

### Event Handling:

#### On PointerDown:

* If inside rect:

    * state = Pressed
    * acquire pointer capture

#### On PointerMove:

* If capture is active:

    * if pointer is still inside → Pressed
    * else → Hovered or Normal depending on hit

#### On PointerUp:

* Release pointer capture
* If pointer still inside:

    * fire `on_click` callback

### Layout:

* Layout child with loose constraints.
* Add padding around child.

### Paint:

* Draw different background based on state.
* Border radius from theme.
* Paint child.

---

# 3.7 **Spacer**

Empty flexible element.

### Structure:

```rust
pub struct Spacer {
    pub min: f32,
    pub max: f32,   // typically infinite
}
```

### Layout:

* Return Size { width=min, height=min } for Row.
* Parent Row/Column distributes extra space to Spacers.

### Events:

* None.

### Paint:

* None.

---

# 3.8 **Divider**

Thin line, horizontal or vertical.

### Structure:

```rust
pub struct Divider {
    pub orientation: Orientation, // H or V
    pub thickness: f32,
    pub color: Color,
}
```

### Layout:

* For horizontal divider:

    * height = thickness
    * width = max constraint
* For vertical divider:

    * width = thickness
    * height = max constraint

### Paint:

* Draw single rect.

---

# 3.9 **ScrollArea**

Critical for trading UI (order book, trade list, blotters).

### Structure:

```rust
pub struct ScrollArea {
    pub content: NodeId,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub max_scroll_x: f32,
    pub max_scroll_y: f32,
    pub show_scrollbars: bool,
}
```

### Event Rules:

#### PointerScroll

* Modify scroll_y or scroll_x based on event.
* Clamp to [0, max_scroll_*].

#### PointerDown

* If clicking on scrollbar → pointer capture for dragging.

#### PointerMove

* If dragging scrollbar: update scroll offset.

#### PointerUp

* Release capture.

### Layout:

1. Determine available viewport (`constraints`).
2. Layout content with **infinite** constraints (content decides).
3. Compute `max_scroll_x/y = content_size - viewport_size`.
4. Return viewport size.

### Paint:

* Apply clip (scene graph ClipNode).
* Paint content offset by -scroll_x, -scroll_y.
* Paint scrollbars (simple rectangles).

---

# 4. Widget Creation APIs (Builder Style)

Halcyon uses **imperative retained-mode construction**, not JSX/react.

Examples:

```rust
let label = Label::new("Submit");

let btn = Button::new(|app| { app.submit_form() })
    .child(label)
    .padding(6.0);

let col = Column::new()
    .spacing(8.0)
    .child(btn)
    .child(Spacer::flex());
```

Later RFCs define a full builder infrastructure.

---

# 5. Integration with WidgetTree

All widgets follow RFC-HAL-010 composition:

* Row/Column have child NodeIds.
* Container/Panel have one child.
* ScrollArea has exactly one content child.
* Dynamic additions handled by DynamicChildren (RFC-HAL-010) later in ListView/Table.

---

# 6. Rendering Guarantees

All widgets:

* produce deterministic primitives,
* rely on theme for color/radius/spacing,
* never do GPU work directly,
* never allocate during paint/layout,
* never store references to theme (only idx or snapshot).

---

# 7. Trading-Specific Considerations

These widgets are intentionally minimal but sufficient:

* **ScrollArea** handles huge lists → order book, trades.
* **Row/Column** build layouts for blotters, chart panes.
* **Button** handles capture correctly for precise interactions.
* **Label** handles decimal fonts (price formatting).
* **Panel** allows grouping of trading components.
* **Container** used to align chart area with side ladders.

These widgets form the base of every trading UI we’ll build.

---

# 8. Implementation Checklist for Claude Code

1. Create `widgets/` module.
2. Implement:

    * container.rs
    * row.rs
    * column.rs
    * panel.rs
    * label.rs
    * button.rs
    * spacer.rs
    * divider.rs
    * scroll_area.rs
3. Follow WidgetTree composition rules.
4. Follow layout rules exactly.
5. Use theme colors and radii.
6. No allocations during layout/paint.
7. Add basic tests for:

    * Row spacing
    * Column alignment
    * Button state transitions
    * ScrollArea scroll bounds
    * Nested layouts
