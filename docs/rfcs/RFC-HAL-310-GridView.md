# RFC-HAL-310: **Navigator — Multi-View Content Browser**

### *Configurable Data Browser with View Modes and Hierarchical Navigation*

**Author:** Daedalus
**Status:** Draft (v2 — supersedes GridView-only draft)
**Depends on:** RFC-HAL-002 (Constitution), RFC-HAL-188 (DataSource),
RFC-HAL-086 (ScrollArea), RFC-HAL-135 (Selection),
RFC-HAL-228 (NavigationHost), RFC-HAL-231 (Navigation Guard)

---

# 1. Purpose

Navigator is a configurable content browsing widget. At
minimum, it's a flat grid of cards. At maximum, it's a
multi-view data browser with hierarchical navigation
integrated through NavigationHost.

The widget scales from simple to complex via configuration,
not subclassing:

| Complexity | What |
|---|---|
| Minimal | Cards in a grid (current GridView) |
| + view modes | Grid / List / Thumbnail via SegmentedControl |
| + navigation | Double-click drills in, back goes up |
| + integration | NavigationHost coordination with external controls |

Navigator owns the **content projection**. Everything else —
tree sidebars, breadcrumbs, search bars, status strips — is
composed AROUND Navigator by the consumer.

---

# 2. Architectural Position

```
NavigationHost (RFC-HAL-228 — framework core)
    ↕ NavigationIntent / NavigationState
Navigator (this RFC — content projection widget)
    ├── view_mode: Grid | List | Thumbnail | SmallIcon
    ├── data: Rc<RefCell<dyn NavigatorDataSource>>
    ├── painter: Rc<dyn CardPainter> (for Grid/Thumbnail modes)
    ├── selection: OrderedSelectionState<RowId>
    ├── policy: NavigatorPolicy
    └── navigation: Option<NavigatorNavigation>

    ↕ NavigationIntent (same bus)
Consumer's sidebar / breadcrumbs / search (composed AROUND)
```

**Two layers of navigation:**

- **NavigationHost** — screen-level. Push/Pop screens.
  Framework infrastructure owned by App. Navigator does
  NOT own NavigationHost.
- **Navigator** — content-level. Browse items, drill into
  folders, switch view modes. A widget that participates
  on the NavigationHost bus.

Navigator emits `NavigationIntent::NavigateTo(node_id)` when
the user drills in. NavigationHost resolves it (guard-gated).
Navigator observes `NavigationState.current` and re-queries
its DataSource for the new location's items.

External controls (tree sidebar, breadcrumbs) emit the same
intents on the same bus. Navigator doesn't know or care who
initiated the navigation.

---

# 3. What Navigator Is NOT

- **Not NavigationHost.** Navigator is a participant on the
  NavigationHost bus, not the bus itself. Navigator does not
  own navigation state — NavigationHost does.
- **Not FlowGrid.** FlowGrid is a CSS flex-wrap layout
  primitive. No virtualization, no identity, no selection.
- **Not a spreadsheet.** No cell editing, no column headers
  (List mode uses ListView internally, which has headers).
- **Not a layout container.** Cards are delegate-painted,
  not widget children.
- **Not a file manager.** Navigator doesn't know what
  "files" or "folders" are. The consumer's DataSource
  defines what items exist at a location and which items
  are navigable containers.

---

# 4. View Modes

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigatorViewMode {
    /// Cards in a tile grid. Consumer provides CardPainter.
    Grid,
    /// Columnar table. Uses ListView internally.
    List,
    /// Large preview cards (bigger grid, preview-oriented painter).
    Thumbnail,
    /// Compact icon + name in horizontal flow.
    SmallIcon,
}
```

Each mode is a different layout strategy over the SAME
DataSource with the SAME selection state. The consumer
switches mode at runtime — Navigator rebuilds its internal
content widget. Selection transfers.

### 4.1 Mode Implementation

| Mode | Internal widget | Card size |
|---|---|---|
| Grid | GridViewBody (current impl) | Config-driven |
| List | ListView (existing widget) | Row height from theme |
| Thumbnail | GridViewBody with large cards | Config-driven (e.g., 160×140) |
| SmallIcon | GridViewBody with small cards | Config-driven (e.g., 140×22) |

Grid, Thumbnail, and SmallIcon all use the same GridViewBody
with different `NavigatorConfig` presets. List delegates to
the existing ListView widget.

### 4.2 Config Presets

```rust
impl NavigatorConfig {
    /// Standard card grid — 200×140, 12px gaps.
    pub fn grid() -> Self { ... }

    /// Columnar table — delegates to ListView.
    pub fn list() -> Self { ... }

    /// Large preview tiles — 160×140, 12px gaps.
    pub fn thumbnail() -> Self { ... }

    /// Compact icon + name — 140×22, 4px gaps.
    pub fn small_icon() -> Self { ... }

    /// Classic OS icon view — 80×72, 8px gaps.
    pub fn icon() -> Self { ... }

    /// Wide tile — 240×60, icon left, text right.
    pub fn tile() -> Self { ... }
}
```

---

# 5. NavigatorDataSource

Extends the FROZEN `DataSource` trait with one concept: an
item can be a navigable container.

```rust
pub trait NavigatorDataSource: DataSource {
    /// If this item is a navigable container, return its
    /// NavigationNodeId. Items with children can be drilled
    /// into via double-click or Enter.
    ///
    /// Default: None (flat collection, no hierarchy).
    fn navigation_node(&self, row: RowId) -> Option<NavigationNodeId> {
        None
    }

    /// Return items at the given navigation location.
    /// Called when NavigationHost's current node changes.
    ///
    /// Default: delegates to row_ids() (flat, ignores location).
    fn items_at(&self, _location: NavigationNodeId) -> &[RowId] {
        self.row_ids()
    }
}
```

**Flat usage:** Don't override either method. Navigator
behaves as the current GridView — flat list, no hierarchy.

**Hierarchical usage:** Override both. `navigation_node`
maps items to locations. `items_at` returns the items
visible at a location. Navigator calls `items_at(current)`
when the location changes.

`DataSource` is FROZEN. `NavigatorDataSource` is a new trait
that requires `DataSource`. Existing DataSource impls work
unchanged (just add an empty `impl NavigatorDataSource for
MySource {}`).

---

# 6. Navigation Integration

### 6.1 NavigatorNavigation

Optional. Navigator works without it (flat mode, current
GridView behavior).

```rust
pub struct NavigatorNavigation {
    /// Reference to the shared NavigationHost.
    pub host: Rc<RefCell<NavigationHost>>,
    /// Observed location (last-seen NavigationState.current).
    /// When host.state.current != observed, Navigator re-queries.
    observed_location: NavigationNodeId,
}
```

### 6.2 Internal Navigation (double-click / Enter)

When the user double-clicks or presses Enter on a navigable
item:

```rust
if let Some(node_id) = data.navigation_node(row_id) {
    host.borrow_mut().apply(NavigationIntent::NavigateTo(node_id));
    // NavigationHost updates state
    // Navigator observes change in update(), re-queries items_at()
}
```

### 6.3 External Navigation

An external control (tree sidebar, breadcrumb) calls
`host.borrow_mut().apply(NavigationIntent::NavigateTo(...))`.
Navigator sees the state change in `update()` and re-queries.
No coupling between Navigator and the external control.

### 6.4 Back Navigation

Escape (when nothing is selected) or a Back button emits
`NavigationIntent::NavigateBack`. NavigationHost pops the
path. Navigator re-queries.

### 6.5 Location Change Detection

In `update()`:

```rust
if let Some(ref mut nav) = self.navigation {
    let host = nav.host.borrow();
    if host.current() != nav.observed_location {
        nav.observed_location = host.current();
        // Re-query data source for new location
        let source = self.source.borrow();
        let items = source.items_at(nav.observed_location);
        self.state.borrow_mut().row_ids = items.to_vec();
    }
}
```

---

# 7. Data Model

```rust
pub struct NavigatorConfig {
    /// Card width in logical pixels.
    pub card_width: f32,
    /// Card height in logical pixels.
    pub card_height: f32,
    /// Horizontal gap between cards.
    pub gap_x: f32,
    /// Vertical gap between card rows.
    pub gap_y: f32,
    /// Horizontal alignment when cards don't fill the row.
    pub alignment: GridAlignment,
    /// Card corner radius.
    pub card_radius: f32,
    /// Card background color. None = theme surfaces.content.
    pub card_background: Option<Color>,
    /// Card border color. None = theme borders.subtle.
    pub card_border: Option<Color>,
    /// Card border width.
    pub card_border_width: f32,
    /// Active view mode.
    pub view_mode: NavigatorViewMode,
    /// Interaction policy.
    pub policy: NavigatorPolicy,
}
```

---

# 8. CardPainter

Same as current GridView. Navigator does not paint card
internals. A consumer-provided painter handles all card
content:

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

Navigator paints chrome (background, border, selection
highlight, hover). CardPainter paints interior. Active in
Grid, Thumbnail, and SmallIcon modes. Ignored in List mode
(ListView handles cell rendering via its own painter/adapter).

### 8.1 Built-In IconCardPainter (Future)

Standard icon + label layout for the common case:

```rust
pub struct IconCardPainter {
    icon_fn: Box<dyn Fn(RowId, &dyn DataSource) -> Option<(IconId, Color)>>,
    name_column: ColumnId,
    detail_column: Option<ColumnId>,
    icon_size: f32,
    max_label_lines: u8,
}
```

Paints icon centered at top, name centered below, optional
detail line. Suitable for icon_view and grid presets.
Future addition — not in initial implementation.

---

# 9. Selection

Reuses `OrderedSelectionState` from `src/core/ordered_selection/`.

Identical to current GridView selection. Shared with ListView
via `Rc<RefCell<OrderedSelectionState>>` for mode switching.

Selection persists across view mode changes. Selection clears
on location change (navigating to a different folder).

---

# 10. Keyboard Navigation

| Key | Action |
|-----|--------|
| ← | Move cursor left (clamp at start) |
| → | Move cursor right (clamp at end) |
| ↑ | Move cursor up (same column, previous row) |
| ↓ | Move cursor down (same column, next row) |
| h/j/k/l | Vim: left/down/up/right (clamp, no wrap) |
| Home | First item |
| End | Last item |
| PageUp/Down | Scroll by viewport height |
| Enter | Activate item. If navigable → drill in |
| Space | Toggle selection on cursor item |
| Ctrl+A | Select all (Multi/Reorderable) |
| Escape | Clear selection. If navigation enabled and selection already clear → navigate back |

Cursor movement auto-reveals with breathing room
(`reveal_margin = gap_y`).

---

# 11. Policy

```rust
pub enum NavigatorPolicy {
    /// Display only. No selection, no keyboard nav, no drag.
    DisplayOnly,
    /// Single selection. Click selects one item.
    SingleSelect,
    /// Multi selection. Ctrl/Shift for multi-select.
    MultiSelect,
    /// Multi selection + drag-to-reorder.
    Reorderable,
}
```

Default: `SingleSelect`.

---

# 12. Events

```rust
pub enum NavigatorEvent {
    /// Single click on an item.
    ItemClicked(RowId),
    /// Double click on an item.
    ItemDoubleClicked(RowId),
    /// Enter key on focused item (or double-click on non-navigable).
    ItemActivated(RowId),
    /// Selection set changed.
    SelectionChanged,
    /// User drilled into a navigable item (Enter or double-click).
    /// Consumer should verify NavigationHost state updated.
    Navigated(NavigationNodeId),
    /// Drag reorder completed.
    ItemReordered {
        item: RowId,
        insert_before: Option<RowId>,
    },
    /// Multi-item drag reorder completed.
    ItemsReordered {
        items: Vec<RowId>,
        insert_before: Option<RowId>,
    },
}
```

---

# 13. Architecture (Internal)

```
Navigator (container — owns config, navigation, mode)
  └─ ScrollArea (vertical only)
       └─ NavigatorBody (paints visible items in current mode)
```

Same Container + ScrollArea + Body pattern as OrderBook and
the current GridView. `Rc<RefCell<NavigatorState>>` shared
between container and body.

NavigatorBody handles Grid/Thumbnail/SmallIcon modes
directly (same as current GridViewBody). For List mode,
Navigator swaps the body for a ListView child. The
ScrollArea + body subtree is rebuilt on mode change.

---

# 14. Drag-to-Reorder

Identical to current GridView (§12.1 of the original RFC).
Ghost card, gap animation via shift_offsets, multi-item
drag with stacked count badge. Only active in Reorderable
policy and Grid/Thumbnail/SmallIcon modes. Not supported
in List mode (ListView has its own column drag-reorder).

---

# 15. Invariants

**INV-310-0:** Navigator uses `NavigatorDataSource` which
extends the FROZEN `DataSource` trait. No modifications to
DataSource.

**INV-310-1:** Virtualized. Only visible items painted.

**INV-310-2:** Card dimensions fixed per config.

**INV-310-3:** Column count adapts to available width.

**INV-310-4:** Selection uses `OrderedSelectionState`.
Shared with ListView for mode switching.

**INV-310-5:** CardPainter receives read-only DataSource
during paint. No mutation. Constitution §4.7.

**INV-310-6:** Does NOT use TabularSubstrate (Grid modes).
List mode delegates to ListView which uses it.

**INV-310-7:** Drag reorder visual-only during drag.
Constitution §4.7/§3.8.

**INV-310-8:** Reorder commits via event. Navigator never
mutates DataSource directly.

**INV-310-9:** Navigator does NOT own NavigationHost.
Navigator participates on the bus. NavigationHost is owned
by the consumer (Screen, App, or shared context).

**INV-310-10:** Location changes are detected in `update()`.
Navigator re-queries DataSource for the new location.
No data mutation during paint or layout.

**INV-310-11:** View mode changes rebuild the body subtree.
Selection persists. Scroll position resets.

---

# 16. Forbidden Behaviors

**FORBID-310-0:** Navigator must NOT create child widgets
for cards. Cards are delegate-painted. Widget tree cost is
constant regardless of item count.

**FORBID-310-1:** No horizontal scroll in Grid modes.
Column count adapts to width.

**FORBID-310-2:** No DataSource mutation during paint/layout.

**FORBID-310-3:** No sorting or filtering by Navigator.
Consumer controls row order via DataSource.

**FORBID-310-4:** No DataSource row order mutation during drag.

**FORBID-310-5:** Navigator must NOT own or create a
NavigationHost. It receives an optional reference.

**FORBID-310-6:** Navigator must NOT directly mutate
NavigationHost state outside of `apply()`. All navigation
goes through the intent mechanism.

---

# 17. Consumer API

### 17.1 Flat (no navigation, current GridView equivalent)

```rust
let nav = Navigator::new(source, painter)
    .with_config(NavigatorConfig::grid());
```

### 17.2 With view switching

```rust
// Consumer's toolbar has a SegmentedControl
let nav = Navigator::new(source, painter)
    .with_config(NavigatorConfig::grid());

// On mode change:
nav.set_view_mode(NavigatorViewMode::List);
nav.set_view_mode(NavigatorViewMode::Thumbnail);
```

### 17.3 With hierarchical navigation

```rust
let host = Rc::new(RefCell::new(NavigationHost::new(ROOT_NODE)));

let nav = Navigator::new(source, painter)
    .with_config(NavigatorConfig::grid())
    .with_navigation(host.clone());

// External tree sidebar uses same host:
// host.borrow_mut().apply(NavigationIntent::NavigateTo(folder_id));
// Navigator picks it up in update() automatically.
```

### 17.4 Full browser composition (consumer-side)

```rust
// Consumer's Screen::build():
let split = SplitPane::horizontal();
    // Left: TreeView wired to same NavigationHost
    // Right: Navigator
let breadcrumbs = Breadcrumbs::from_nav_path(host.borrow().path());
let mode_switcher = SegmentedControl::new(["Grid", "List", "Thumb"]);
let navigator = Navigator::new(source, painter)
    .with_config(NavigatorConfig::grid())
    .with_navigation(host.clone());
```

Navigator owns the content projection. Everything around
it is the consumer's composition.

---

# 18. Implementation Phases

Current GridView code (Phases 1-6) is preserved. The
evolution path:

**Phase 7:** Rename GridView → Navigator. Types:
`Navigator`, `NavigatorBody`, `NavigatorConfig`,
`NavigatorState`, `NavigatorEvent`, `NavigatorPolicy`,
`NavigatorViewMode`. Module: `src/widgets/navigator/`.

**Phase 8:** Add `NavigatorDataSource` trait. Default
impls return flat behavior. Add `NavigatorNavigation`
struct. Wire location change detection in `update()`.

**Phase 9:** Add `NavigatorViewMode` enum and config
presets. Grid mode = current behavior. List mode
creates ListView internally.

**Phase 10:** Wire NavigationHost integration. Double-click
on navigable item emits `NavigateTo`. Escape with empty
selection emits `NavigateBack`. Location change re-queries
data.

---

# 19. Acceptance Criteria

All original GridView criteria (1-18) remain valid, plus:

19. View mode switching preserves selection
20. NavigatorDataSource with flat defaults = GridView behavior
21. Double-click on navigable item drills in via NavigationHost
22. External navigation (tree sidebar) updates Navigator content
23. Escape with no selection navigates back (if navigation enabled)
24. Location change clears selection
25. Config presets produce correct card sizes

---

# 20. Consistency Matrix (RFC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Navigator in tree. Cards delegate-painted. |
| B — Phase Separation | Preserved. Navigation detected in update(). Paint pure. |
| C — ID-based Identity | Preserved. Items by RowId. Locations by NavigationNodeId. |
| D — Pure Data | Preserved. DataSource is pure. CardPainter is pure rendering. |
| E — GPU-First | Preserved. Standard scene graph primitives. |
| F — Sovereignty | Preserved. NavigationHost is Halcyon-owned, not OS. |

---

# 21. Relationship to Existing Code

| Component | Relationship |
|-----------|-------------|
| `DataSource` (RFC-188) | **Extended.** `NavigatorDataSource` adds hierarchy. FROZEN contract unchanged. |
| `NavigationHost` (RFC-228) | **Integrated.** Navigator participates on the bus. Does not own it. |
| `NavigationGuard` (RFC-231) | **Respected.** All navigation goes through guard-gated `apply()`. |
| `OrderedSelectionState` | **Reused.** Shared across view modes and with external ListView. |
| `ScrollArea` (RFC-086) | **Reused.** Vertical scroll container. |
| `ListView` | **Used internally** for List view mode. |
| `TabularSubstrate` | **NOT used** by Grid modes. Used by ListView in List mode. |
| `FlowGrid` | **NOT related.** Layout primitive, not a data browser. |
| `Breadcrumbs` (RFC-220) | **Consumer composes.** Projects NavigationHost path. |
| `TreeView` (RFC-262) | **Consumer composes.** Sidebar that shares NavigationHost. |
| `SegmentedControl` (RFC-274) | **Consumer composes.** View mode switcher. |
