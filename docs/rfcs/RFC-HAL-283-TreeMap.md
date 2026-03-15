# RFC-HAL-283: **TreeMap — Hierarchical Area-Proportional Visualization**

### *Space-Filling Display of Hierarchical Weighted Data*

**Author:** Daedalus
**Status:** Draft (Binding upon adoption)
**Depends on:**

* RFC-HAL-002 (Constitution & Architectural Invariants)
* RFC-PM-006 (Rendering Pre-Flight Checklist)

---

# 1. Purpose

Define a widget that renders hierarchical data as nested rectangles where each cell's area is proportional to its weight. The TreeMap is the standard visualization for "what takes up the most space" across any domain: stock market heatmaps, disk usage, budget allocation, code complexity, portfolio composition, resource consumption.

The widget is non-opinionated — it renders rectangles from weighted tree data. It does not know about stocks, files, or budgets.

---

# 2. Data Model

```rust
/// A node in the treemap data tree.
#[derive(Debug, Clone)]
pub struct TreeMapNode {
    pub id: u64,
    pub label: String,
    pub detail: Option<String>,       // secondary text (e.g., "+1.63%", "Sales: 1,218,657")
    pub weight: f64,                  // determines cell area (must be > 0)
    pub color: Option<Color>,         // explicit color; if None, derived from color_value + mapping
    pub color_value: Option<f64>,     // metric for color mapping (can differ from weight)
    pub children: Vec<TreeMapNode>,
}
```

### Invariants

**INV-283-D1: Weight Must Be Positive**
`weight` must be > 0 for visible nodes. Zero or negative weight nodes are excluded from layout.

**INV-283-D2: Color and Size Are Independent**
`weight` controls cell area. `color_value` controls cell color. These can represent different metrics (e.g., size = market cap, color = % change). If `color_value` is `None`, color falls back to `color` field or category default.

**INV-283-D3: Leaf vs Branch**
Leaf nodes (no children) render as filled cells. Branch nodes (has children) render as containers with header bars and nested children inside.

**INV-283-D4: Depth Unlimited**
The tree can be arbitrarily deep. Practical limit is visual — at deep nesting, border overhead consumes cell space.

---

# 3. Layout Algorithms

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TreeMapLayout {
    #[default]
    Squarified,
    SliceAndDice,
    Strip,
    Binary,
}
```

**INV-283-L1: Squarified (Default)**
Bruls/Huizing/van Wijk (2000). Produces cells with aspect ratios close to 1:1. Best for readability. Does NOT preserve input ordering.

**INV-283-L2: Slice-and-Dice**
Alternating horizontal/vertical splits at each depth level. Preserves input ordering. Produces thin strips at deep nesting.

**INV-283-L3: Strip**
Bederson/Shneiderman/Wattenberg (2002). Compromise: better aspect ratios than slice-and-dice, partially preserves ordering.

**INV-283-L4: Binary**
Recursive bisection by weight. Balanced splits.

**INV-283-L5: Algorithm Is Selectable**
Builder: `.with_layout(TreeMapLayout::Squarified)`. Default: Squarified.

**INV-283-L6: Layout Is Pure**
Layout computation is a pure function: `(nodes, bounding_rect, algorithm) → Vec<CellRect>`. No mutation, no side effects. Can be cached and invalidated on data change.

---

# 4. Color Mapping

```rust
#[derive(Debug, Clone)]
pub enum TreeMapColorMapping {
    /// Direct: each node's `color` field is used. Fallback to theme default.
    Direct,
    /// Continuous gradient mapped from color_value range.
    Gradient {
        min_color: Color,
        max_color: Color,
        mid_color: Option<Color>,  // for diverging gradients (e.g., red-white-green)
        min_value: f64,
        max_value: f64,
    },
    /// Discrete color classes.
    Discrete {
        thresholds: Vec<(f64, Color)>,  // sorted ascending: value < threshold → color
    },
    /// Category: each top-level branch gets a distinct color, children inherit with depth tinting.
    Category {
        palette: Vec<Color>,
    },
    /// Custom callback.
    Custom(Box<dyn Fn(&TreeMapNode) -> Color>),
}
```

**INV-283-C1: Gradient Diverging**
When `mid_color` is set, the gradient diverges: `min_value → min_color`, `0 (or midpoint) → mid_color`, `max_value → max_color`. This is the Finviz red-white-green pattern.

**INV-283-C2: Depth Tinting**
In Category mode, children at depth N are tinted lighter/darker than their parent. Each depth step adjusts lightness by a fixed factor (e.g., ±5%).

**INV-283-C3: Color Independence**
Color mapping operates on `color_value`, NOT `weight`. If `color_value` is `None`, the node uses its `color` field or inherits from parent.

---

# 5. Widget Architecture

```rust
pub struct TreeMap {
    id: WidgetInternalId,
    root: TreeMapNode,
    layout_algo: TreeMapLayout,
    color_mapping: TreeMapColorMapping,
    /// Current drill-down path (empty = showing root).
    drill_path: Vec<u64>,
    /// Interaction state.
    hovered_cell: Option<u64>,
    selected_cell: Option<u64>,
    focused: bool,
    in_capture: bool,
    /// Cached layout (invalidated on data/size change).
    cached_cells: Vec<CellRect>,
    cached_bounds: Option<RectF>,
    /// Callbacks.
    on_select: Option<Box<dyn FnMut(u64, &TreeMapNode)>>,
    on_drill: Option<Box<dyn FnMut(&[u64])>>,  // drill path changed
    /// Visual config.
    show_headers: bool,         // branch nodes show header bars
    cell_padding: f32,          // gap between cells
    border_width: f32,          // cell border thickness
    min_cell_area: f32,         // cells below this area are hidden
    cushion_shading: bool,      // 3D gradient within cells
}
```

### Builders

```rust
TreeMap::new(root_node)
    .with_layout(TreeMapLayout::Squarified)
    .with_color_mapping(TreeMapColorMapping::Gradient { ... })
    .with_cushion_shading(true)
    .with_cell_padding(1.0)
    .with_min_cell_area(16.0)
    .on_select(|id, node| { ... })
    .on_drill(|path| { ... })
```

---

# 6. Rendering

**INV-283-R1: Pipeline Safety**
All cell rendering uses `push_rect` only. Cell borders use `push_border_rect`. Text uses `push_text_with_backgrounds`. Per RFC-PM-006.

**INV-283-R2: Cell Content**
- Large cells: label + detail text, centered
- Medium cells: label only, centered
- Small cells: label truncated with ellipsis
- Tiny cells (below `min_cell_area`): no text, just colored rect

Text sizing: primary label at `font_size`, detail at `font_size - 2`. Both use `compute_control_text_baseline_y`.

**INV-283-R3: Branch Headers**
When `show_headers == true`, branch nodes render a thin header bar (category name) at the top of their allocated rect. Children are laid out in the remaining space below.

**INV-283-R4: Cushion Shading**
When enabled, each cell renders with a subtle gradient (lighter at top-left, darker at bottom-right) giving 3D depth perception. This uses `paint_linear_gradient` per cell — performance consideration for thousands of cells.

**INV-283-R5: Hover Highlight**
Hovered cell renders with a brightened border or lightened fill (lerp toward white by 0.15).

**INV-283-R6: Selection**
Selected cell renders with `accents.primary` border, 2px width.

**INV-283-R7: Z-Ordering**
Nesting depth determines z-order. Parent backgrounds at z=base, child cells at z=base+1, text at z=base+2.

---

# 7. Interaction

### Capture Model

**INV-283-I1: Same Convention**
Navigation/Editing capture protocol. Click or Enter enters capture. Escape exits.

### Pointer

**INV-283-I2: Hover**
Pointer move updates `hovered_cell`. Cell highlights on hover. Tooltip shows full node details.

**INV-283-I3: Click**
Click on a leaf cell → select it, fire `on_select`. Click on a branch header → drill into that branch.

**INV-283-I4: Double-Click**
Double-click on any cell → drill into it (if it has children). The subtree fills the entire widget.

**INV-283-I5: Right-Click**
Context menu callback with cell ID.

### Keyboard (Capture Mode)

**INV-283-I6: Arrow Navigation**
Arrow keys move selection between visible cells. Movement follows spatial adjacency (right/left/up/down based on cell positions), not tree order.

**INV-283-I7: Enter/Space**
On a branch cell → drill in. On a leaf cell → select + commit.

**INV-283-I8: Escape/Backspace**
Pop one level of drill-down. If at root, exit capture.

### Drill-Down

**INV-283-I9: Drill Path**
`drill_path: Vec<u64>` tracks the sequence of node IDs drilled into. At each level, the drilled node's children fill the entire widget.

**INV-283-I10: Breadcrumb**
The widget can expose `drill_path` for an external Breadcrumbs widget to display. The TreeMap itself does NOT render breadcrumbs — that's composition.

**INV-283-I11: Drill Animation (Tier 2)**
Future: animate the drill transition (clicked cell expands to fill, children appear within). Initially: snap.

---

# 8. Performance

**INV-283-P1: Layout Caching**
Layout is recomputed only when data changes or widget size changes. The `cached_cells` Vec is reused across paint frames.

**INV-283-P2: Culling**
Cells with area below `min_cell_area` are excluded from both layout and paint. This prevents painting thousands of invisible 1-pixel cells.

**INV-283-P3: Text Culling**
Text is only shaped and rendered for cells large enough to display it. `cell.width > min_text_width && cell.height > font_size`.

**INV-283-P4: Target**
Should handle 5,000+ leaf nodes at 60fps. The Finviz S&P 500 map has ~500 cells; a full Russell 2000 map has ~2000. The squarified algorithm is O(n log n).

---

# 9. Proportion Bar (Sub-Feature)

A simplified single-row variant for non-hierarchical proportional display (disk usage, budget breakdown, portfolio allocation).

```rust
pub struct ProportionBar {
    segments: Vec<ProportionSegment>,
    // ... standard widget fields
}

pub struct ProportionSegment {
    pub label: String,
    pub value: f64,
    pub color: Color,
}
```

**INV-283-PB1: Horizontal Segments**
Segments rendered left-to-right, widths proportional to values. Total width = widget width.

**INV-283-PB2: Labels**
Segment labels rendered inside if the segment is wide enough, otherwise hidden or shown in tooltip.

**INV-283-PB3: Hover**
Hovering a segment shows tooltip with label + value + percentage.

**INV-283-PB4: Optional Stacking**
Multiple ProportionBars can be stacked vertically for comparison (e.g., disk A vs disk B).

This is a separate widget (`ProportionBar`), not a mode of TreeMap, because it has fundamentally different layout (single row, no nesting, no drill-down).

---

# 10. Acceptance Criteria

### TreeMap
- Squarified layout produces near-square cells for uniform data
- Three-level nesting renders correctly (sector → industry → stock)
- Continuous gradient color mapping works (red-green diverging)
- Discrete color class mapping works with legend
- Category color with depth tinting works
- Drill-down: double-click fills widget with subtree, Escape pops back
- Hover highlight + tooltip
- Cell text scales appropriately — large cells get full text, small cells get nothing
- 500+ cells render at 60fps
- Layout algorithm selectable (squarified, slice-and-dice)
- Branch headers visible when enabled

### ProportionBar
- Segments render proportionally
- Labels inside wide segments, hidden in narrow ones
- Hover tooltip shows label + value + percentage
- Multiple bars stack for comparison

---

# 11. Non-Goals

- 3D treemaps (cushion shading is 2D gradient, not actual 3D)
- Voronoi treemaps (circular/organic layouts — exotic algorithm, not standard)
- Animated real-time data streaming (future — initial version: set_data + invalidate)
- Comparison mode (two treemaps side by side — composition, not widget feature)
- Built-in legend widget (compose with existing Legend widget)
- Filtering (application responsibility — filter data before passing to widget)
