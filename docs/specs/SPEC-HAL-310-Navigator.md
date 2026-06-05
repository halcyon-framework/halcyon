# SPEC-HAL-310: **Navigator — Multi-View Content Browser**

### *Configurable Data Browser with View Modes and Hierarchical Navigation*

**Author:** Daedalus
**Status:** Draft (v3)
**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-188 (DataSource),
SPEC-HAL-086 (ScrollArea), SPEC-HAL-135 (Selection),
SPEC-HAL-136 (Transactional Selection),
SPEC-HAL-228 (NavigationHost), SPEC-HAL-231 (Navigation Guard)

---

# 1. Purpose

Navigator is a configurable content browsing widget. At
minimum, it's a flat list of items in a single view mode.
At maximum, it's a multi-view data browser with hierarchical
navigation integrated through NavigationHost.

The widget scales from simple to complex via configuration,
not subclassing:

| Complexity | What |
|---|---|
| Minimal | Items in a single view mode (e.g., icon grid) |
| + view modes | Switch between Details / Icons / Tiles / etc. |
| + navigation | Double-click drills in, back goes up |
| + integration | NavigationHost coordination with external controls |

Navigator owns the **content projection**. Everything else —
tree sidebars, breadcrumbs, search bars, status strips — is
composed AROUND Navigator by the consumer.

---

# 2. Architectural Position

```
NavigationHost (SPEC-HAL-228 — framework core)
    ↕ NavigationIntent / NavigationState
Navigator (this SPEC — content projection widget)
    ├── policy: NavigatorPolicy (struct — composable)
    ├── data: Rc<RefCell<dyn NavigatorDataSource>>
    ├── painter: Rc<dyn CardPainter> (for grid-based modes)
    ├── selection: OrderedSelectionState<RowId>
    └── navigation: Option<NavigatorNavigation>

    ↕ NavigationIntent (same bus)
Consumer's sidebar / breadcrumbs / search (composed AROUND)
```

**Two layers of navigation:**

- **NavigationHost** — screen-level. Push/Pop screens.
  Framework infrastructure owned by App. Navigator does
  NOT own NavigationHost.
- **Navigator** — content-level. Browse items, drill into
  containers, switch view modes. A widget that participates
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
- **Not a spreadsheet.** No cell editing. Details mode uses
  ListView internally, which has column headers.
- **Not a layout container.** Items in grid-based modes are
  delegate-painted, not widget children.
- **Not a file manager.** Navigator doesn't know what
  "files" or "folders" are. The consumer's DataSource
  defines what items exist at a location and which items
  are navigable containers.
- **Not opinionated about visual style.** Navigator does not
  impose card chrome (backgrounds, borders, corner radii).
  Visual item styling is entirely the CardPainter's concern.

---

# 4. View Modes

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavigatorViewMode {
    /// Columnar table with headers: Name, Date, Type, Size.
    /// Uses ListView internally.
    Details,
    /// Compact icon + name, vertical-first multi-column flow.
    /// Uses List (basic virtualizing list) internally.
    List,
    /// Small icon centered, name below. Grid flow.
    SmallIcon,
    /// Medium icon centered, name below. Grid flow.
    Icon,
    /// Large icon/preview centered, name below. Grid flow.
    LargeIcon,
    /// Extra large icon/preview, name below. Grid flow.
    ExtraLargeIcon,
    /// Wide card: icon left, name + metadata lines right.
    Tile,
    /// Full-width row: icon left, name + type + date + size
    /// stacked right. Richest glanceable mode before Details.
    Content,
}
```

Each mode is a different layout strategy over the SAME
DataSource with the SAME selection state. The consumer
switches mode at runtime — Navigator rebuilds its internal
content widget. Selection transfers.

### 4.1 Mode Implementation

| Mode | Internal Widget | Layout |
|---|---|---|
| Details | **ListView** (existing) | Columnar rows with headers |
| List | **List** (basic) | Compact rows, column-first flow |
| SmallIcon | NavigatorBody | Grid, ~80×80 cells |
| Icon | NavigatorBody | Grid, ~100×96 cells |
| LargeIcon | NavigatorBody | Grid, ~128×120 cells |
| ExtraLargeIcon | NavigatorBody | Grid, ~256×220 cells |
| Tile | NavigatorBody | Grid, wide ~240×60 cards |
| Content | NavigatorBody | Full-width rows, ~height 64 |

Details delegates to the existing ListView widget. List
delegates to the existing List widget. All other modes use
NavigatorBody (the current grid-based body) with different
item dimensions.

### 4.2 Config Presets

```rust
impl NavigatorConfig {
    /// Columnar table — delegates to ListView.
    pub fn details() -> Self { ... }

    /// Compact icon + name, column-first flow — delegates to List.
    pub fn list() -> Self { ... }

    /// Small icons ~80×80, 8px gaps.
    pub fn small_icon() -> Self { ... }

    /// Medium icons ~100×96, 12px gaps.
    pub fn icon() -> Self { ... }

    /// Large icons ~128×120, 12px gaps.
    pub fn large_icon() -> Self { ... }

    /// Extra large icons/previews ~256×220, 16px gaps.
    pub fn extra_large_icon() -> Self { ... }

    /// Wide tile — ~240×60, icon left, text right, 8px gaps.
    pub fn tile() -> Self { ... }

    /// Content row — full width, ~64px height, icon left,
    /// name + type + date + size stacked right.
    pub fn content() -> Self { ... }
}
```

---

# 5. Policy

Navigator's interaction surface is governed by a composable
policy struct, following the `TabularIntentPolicy` pattern.
Each axis is independently configurable.

```rust
pub struct NavigatorPolicy {
    /// Which view modes are available. Consumer controls this.
    /// Navigator only allows switching to modes in this set.
    /// If only one mode is listed, mode switching is disabled.
    pub allowed_modes: Vec<NavigatorViewMode>,

    /// Default view mode. Must be in allowed_modes.
    pub default_mode: NavigatorViewMode,

    /// Selection cardinality.
    pub selection_mode: SelectionMode,

    /// Immediate (mutate on input) vs Transactional (working
    /// set, requires explicit commit).
    pub interaction_model: SelectionInteractionModel,

    /// When activation callbacks fire.
    pub activation_mode: ActivationMode,

    /// Whether Shift+click/Shift+nav performs range selection.
    pub range_selection: RangePolicy,

    /// Whether hierarchical navigation is enabled.
    /// When true: double-click/Enter on navigable items drills
    /// in, Escape with empty selection navigates back.
    /// When false: double-click/Enter only emits ItemActivated.
    pub navigation_enabled: bool,
}
```

### 5.1 Policy Presets

```rust
impl NavigatorPolicy {
    /// Display only. No selection, no keyboard nav.
    pub fn display_only() -> Self {
        Self {
            allowed_modes: vec![NavigatorViewMode::Icon],
            default_mode: NavigatorViewMode::Icon,
            selection_mode: SelectionMode::None,
            interaction_model: SelectionInteractionModel::Immediate,
            activation_mode: ActivationMode::ExplicitOnly,
            range_selection: RangePolicy::Disabled,
            navigation_enabled: false,
        }
    }

    /// Single-select browser. Click selects, double-click activates.
    pub fn single_select() -> Self {
        Self {
            allowed_modes: vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::Icon,
                NavigatorViewMode::Tile,
            ],
            default_mode: NavigatorViewMode::Details,
            selection_mode: SelectionMode::Single,
            interaction_model: SelectionInteractionModel::Immediate,
            activation_mode: ActivationMode::OnDoubleClick,
            range_selection: RangePolicy::Disabled,
            navigation_enabled: false,
        }
    }

    /// Multi-select browser. Ctrl/Shift for multi-select,
    /// double-click activates.
    pub fn multi_select() -> Self {
        Self {
            allowed_modes: vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::Icon,
                NavigatorViewMode::Tile,
                NavigatorViewMode::LargeIcon,
            ],
            default_mode: NavigatorViewMode::Details,
            selection_mode: SelectionMode::Multi,
            interaction_model: SelectionInteractionModel::Immediate,
            activation_mode: ActivationMode::OnDoubleClick,
            range_selection: RangePolicy::ShiftRange,
            navigation_enabled: false,
        }
    }

    /// File browser. Multi-select, hierarchical navigation,
    /// all view modes.
    pub fn file_browser() -> Self {
        Self {
            allowed_modes: vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::List,
                NavigatorViewMode::SmallIcon,
                NavigatorViewMode::Icon,
                NavigatorViewMode::LargeIcon,
                NavigatorViewMode::ExtraLargeIcon,
                NavigatorViewMode::Tile,
                NavigatorViewMode::Content,
            ],
            default_mode: NavigatorViewMode::Details,
            selection_mode: SelectionMode::Multi,
            interaction_model: SelectionInteractionModel::Immediate,
            activation_mode: ActivationMode::OnDoubleClick,
            range_selection: RangePolicy::ShiftRange,
            navigation_enabled: true,
        }
    }

    /// Asset picker dialog. Transactional selection — user
    /// browses and selects, then commits via OK button.
    pub fn asset_picker() -> Self {
        Self {
            allowed_modes: vec![
                NavigatorViewMode::Details,
                NavigatorViewMode::Icon,
                NavigatorViewMode::Tile,
            ],
            default_mode: NavigatorViewMode::Icon,
            selection_mode: SelectionMode::Multi,
            interaction_model: SelectionInteractionModel::Transactional,
            activation_mode: ActivationMode::ExplicitOnly,
            range_selection: RangePolicy::ShiftRange,
            navigation_enabled: true,
        }
    }
}
```

---

# 6. Data Model

```rust
pub struct NavigatorConfig {
    /// Item width in logical pixels (grid-based modes).
    pub item_width: f32,
    /// Item height in logical pixels (grid-based modes).
    pub item_height: f32,
    /// Horizontal gap between items.
    pub gap_x: f32,
    /// Vertical gap between item rows.
    pub gap_y: f32,
    /// Horizontal alignment when items don't fill the row.
    pub alignment: GridAlignment,
    /// Opt-in fluid fill (grid-based modes). When true, item
    /// width stretches to fill the row content width per
    /// INV-310-13; supersedes `alignment`. Default false.
    pub fill_width: bool,
    /// Active view mode.
    pub view_mode: NavigatorViewMode,
}
```

Navigator does NOT specify visual chrome (backgrounds, borders,
corner radii). The CardPainter is responsible for all item
visuals. Navigator provides the item rect and interaction
state (selected, hovered, focused). The painter decides how
to render.

---

# 7. NavigatorDataSource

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
behaves as a flat item browser — no hierarchy.

**Hierarchical usage:** Override both. `navigation_node`
maps items to locations. `items_at` returns the items
visible at a location. Navigator calls `items_at(current)`
when the location changes.

`DataSource` is FROZEN. `NavigatorDataSource` is a new trait
that requires `DataSource`. Existing DataSource impls work
unchanged (just add an empty `impl NavigatorDataSource for
MySource {}`).

---

# 8. Navigation Integration

### 8.1 NavigatorNavigation

Optional. Navigator works without it (flat mode).
Only active when `policy.navigation_enabled == true`.

```rust
pub struct NavigatorNavigation {
    /// Reference to the shared NavigationHost.
    pub host: Rc<RefCell<NavigationHost>>,
    /// Observed location (last-seen NavigationState.current).
    /// When host.state.current != observed, Navigator re-queries.
    observed_location: NavigationNodeId,
}
```

### 8.2 Internal Navigation (double-click / Enter)

When the user double-clicks or presses Enter on a navigable
item (and `policy.navigation_enabled == true`):

```rust
if let Some(node_id) = data.navigation_node(row_id) {
    host.borrow_mut().apply(NavigationIntent::NavigateTo(node_id));
    // NavigationHost updates state
    // Navigator observes change in update(), re-queries items_at()
}
```

### 8.3 External Navigation

An external control (tree sidebar, breadcrumb) calls
`host.borrow_mut().apply(NavigationIntent::NavigateTo(...))`.
Navigator sees the state change in `update()` and re-queries.
No coupling between Navigator and the external control.

### 8.4 Back Navigation

Escape (when nothing is selected and navigation enabled)
or a Back button emits `NavigationIntent::NavigateBack`.
NavigationHost pops the path. Navigator re-queries.

### 8.5 Location Change Detection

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

# 9. CardPainter

Navigator does not paint item visuals. A consumer-provided
painter handles all item content and styling:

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

Navigator paints interaction overlays only: selection tint,
hover highlight, focus ring. The CardPainter paints everything
else — background, icon, text, borders, whatever the consumer
wants.

Active in all grid-based modes (SmallIcon, Icon, LargeIcon,
ExtraLargeIcon, Tile, Content). Ignored in Details mode
(ListView has its own CellPainter) and List mode (List has
its own rendering).

### 9.1 Built-In IconCardPainter (Future)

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
detail line. Future addition — not in initial implementation.

---

# 10. Selection

Reuses `OrderedSelectionState` from `src/core/ordered_selection/`.

Selection behavior is governed by `NavigatorPolicy`:
- `selection_mode` controls cardinality (None / Single / Multi)
- `interaction_model` controls commit semantics (Immediate / Transactional)
- `range_selection` controls Shift+click/Shift+nav behavior
- `activation_mode` controls when items are "activated"

Selection is shared across view modes via the same
`OrderedSelectionState<RowId>`. Switching modes preserves
selection. Location change (navigating to a different
container) clears selection.

For mode switching with an external widget (e.g., consumer
has a separate ListView showing the same data), selection
can be shared via `Rc<RefCell<OrderedSelectionState>>`.

---

# 11. Keyboard Navigation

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
| Enter | Activate item per policy. If navigable + navigation enabled → drill in |
| Space | Toggle selection on cursor item |
| Ctrl+A | Select all (Multi mode only) |
| Escape | Clear selection. If navigation enabled and selection already clear → navigate back |

Cursor movement auto-reveals with breathing room
(`reveal_margin = gap_y`).

Keyboard navigation is disabled when
`policy.selection_mode == SelectionMode::None`.

---

# 12. Events

```rust
pub enum NavigatorEvent {
    /// Single click on an item.
    ItemClicked(RowId),
    /// Double click on an item.
    ItemDoubleClicked(RowId),
    /// Item activated (per activation_mode policy).
    ItemActivated(RowId),
    /// Selection set changed.
    SelectionChanged,
    /// User drilled into a navigable item (Enter or double-click).
    /// Only emitted when policy.navigation_enabled == true.
    Navigated(NavigationNodeId),
    /// View mode changed.
    ViewModeChanged(NavigatorViewMode),
}
```

---

# 13. Architecture (Internal)

```
Navigator (container — owns config, policy, navigation, mode)
  └─ ScrollArea (vertical only)
       └─ NavigatorBody (grid-based modes)
       └─ List (List mode — basic virtualizing list)
       └─ ListView (Details mode — columnar table)
```

Same Container + ScrollArea + Body pattern as OrderBook and
the current implementation. `Rc<RefCell<NavigatorState>>`
shared between container and body.

NavigatorBody handles grid-based modes directly (SmallIcon,
Icon, LargeIcon, ExtraLargeIcon, Tile, Content). For Details
mode, Navigator swaps the body for a ListView child. For
List mode, Navigator swaps for a List child. The ScrollArea
+ body subtree is rebuilt on mode change during the rebuild
  phase (Phase 3 — Constitution §5).

---

# 14. Drag-to-Reorder (Deferred)

Drag-to-reorder is architecturally designed but deferred from
initial implementation. DataSource owns item order. Reorder
requires a round-trip: Navigator emits reorder intent →
consumer mutates DataSource → DataSource emits invalidation
→ Navigator re-queries. The interaction model and event
definitions will be specified when this feature is
implemented.

The current implementation retains the drag infrastructure
from the GridView phases (DragState, shift_offsets, ghost
card rendering) but this is provisional and will be revisited
when the reorder feature is formally specified.

---

# 15. Invariants

**INV-310-0:** Navigator uses `NavigatorDataSource` which
extends the FROZEN `DataSource` trait. No modifications to
DataSource.

**INV-310-1:** Virtualized. Only visible items painted.

**INV-310-2:** Item *height* is fixed per config preset. Item
*width* is fixed by default and equals `config.item_width`
exactly. An opt-in fluid mode (`config.fill_width == true`)
stretches item width to fill the row per INV-310-13. When
`fill_width == false` (the default), the fixed-width behavior
is preserved verbatim.

**INV-310-3:** Column count adapts to available width
(grid-based modes).

**INV-310-4:** Selection uses `OrderedSelectionState`.
Governed by policy fields (selection_mode,
interaction_model, range_selection). Shared across view
modes and with external widgets.

**INV-310-5:** CardPainter receives read-only DataSource
during paint. No mutation. Constitution §4.7.

**INV-310-6:** Grid-based modes do NOT use TabularSubstrate.
Details mode delegates to ListView which uses it.

**INV-310-7:** Navigator does NOT own NavigationHost.
Navigator participates on the bus. NavigationHost is owned
by the consumer (Screen, App, or shared context).

**INV-310-8:** Location changes are detected in `update()`.
Navigator re-queries DataSource for the new location.
No data mutation during paint or layout.

**INV-310-9:** View mode changes rebuild the body subtree
during rebuild phase (Phase 3). Selection persists.
Scroll position resets.

**INV-310-10:** Navigator does NOT impose visual item styling.
No backgrounds, borders, or corner radii in NavigatorConfig.
CardPainter owns all item visuals.

**INV-310-11:** Policy fields are composable and independent.
Each axis (selection mode, interaction model, activation,
range, navigation, allowed modes) is configured separately.

**INV-310-12:** Allowed modes list is enforced. Navigator
rejects `set_view_mode()` calls for modes not in
`policy.allowed_modes`. Single-mode policies disable mode
switching entirely.

**INV-310-13:** Fluid row fill (opt-in). When
`config.fill_width == true` in a grid-based mode, items fill
the available *content* width — the layout width minus any
reserved vertical-scrollbar space. Column count is the maximum
number of `item_width`-minimum items that fit the content
width (INV-310-3); items never render narrower than
`item_width`. Stretched width =
`(content_width − (cols − 1) · gap_x) / cols`, applied
uniformly. Column count and stretched width MUST derive from
the SAME content width. No residual right gutter beyond
`gap_x`. `fill_width` supersedes `GridAlignment` (no slack
remains to align). When content width is narrower than two
minimum-width items, one item fills the row. Item height is
unaffected.

---

# 16. Forbidden Behaviors

**FORBID-310-0:** Navigator must NOT create child widgets
for items in grid-based modes. Items are delegate-painted.
Widget tree cost is constant regardless of item count.

**FORBID-310-1:** No horizontal scroll in grid-based modes.
Column count adapts to width.

**FORBID-310-2:** No DataSource mutation during paint/layout.

**FORBID-310-3:** No sorting or filtering by Navigator.
Consumer controls row order via DataSource.

**FORBID-310-4:** Navigator must NOT own or create a
NavigationHost. It receives an optional reference.

**FORBID-310-5:** Navigator must NOT directly mutate
NavigationHost state outside of `apply()`. All navigation
goes through the intent mechanism.

**FORBID-310-6:** Navigator must NOT paint item chrome
(backgrounds, borders, corner radii). This is the
CardPainter's responsibility.

---

# 17. Consumer API

### 17.1 Single-mode flat browser

```rust
let nav = Navigator::new(source, painter)
    .with_policy(NavigatorPolicy::single_select());
```

### 17.2 Multi-mode browser

```rust
let nav = Navigator::new(source, painter)
    .with_policy(NavigatorPolicy::multi_select());

// Consumer's toolbar has a SegmentedControl:
nav.set_view_mode(NavigatorViewMode::Details);
nav.set_view_mode(NavigatorViewMode::Icon);
```

### 17.3 Asset picker with transactional selection

```rust
let nav = Navigator::new(source, painter)
    .with_policy(NavigatorPolicy::asset_picker())
    .with_navigation(host.clone());

// User browses and selects items.
// Consumer commits selection via OK button:
// let selected = nav.committed_selection();
```

### 17.4 Full file browser composition (consumer-side)

```rust
// Consumer's Screen::build():
let split = SplitPane::horizontal();
    // Left: TreeView wired to same NavigationHost
    // Right: Navigator
let breadcrumbs = Breadcrumbs::from_nav_path(host.borrow().path());
let mode_switcher = SegmentedControl::new(["Details", "Icons", "Tiles"]);
let navigator = Navigator::new(source, painter)
    .with_policy(NavigatorPolicy::file_browser())
    .with_navigation(host.clone());
```

Navigator owns the content projection. Everything around
it is the consumer's composition.

### 17.5 Custom policy

```rust
let policy = NavigatorPolicy {
    allowed_modes: vec![NavigatorViewMode::Icon, NavigatorViewMode::Details],
    default_mode: NavigatorViewMode::Icon,
    selection_mode: SelectionMode::Single,
    interaction_model: SelectionInteractionModel::Immediate,
    activation_mode: ActivationMode::OnClick,
    range_selection: RangePolicy::Disabled,
    navigation_enabled: false,
};
let nav = Navigator::new(source, painter)
    .with_policy(policy);
```

---

# 18. Implementation Phases

Current code (Phases 1-7) is preserved. The evolution path:

**Phase 7:** ✅ Rename GridView → Navigator. Completed.

**Phase 8:** NavigatorPolicy struct. Replace the
`NavigatorPolicy` enum with the composable struct. Wire
`selection_mode`, `interaction_model`, `activation_mode`,
`range_selection` to `OrderedSelectionState`. Add preset
constructors.

**Phase 9:** NavigatorViewMode enum and config presets.
Add all 8 view modes. Details mode creates ListView
internally. List mode creates List internally. Grid-based
modes use NavigatorBody with different dimensions. Remove
card chrome from NavigatorConfig.

**Phase 10:** `NavigatorDataSource` trait. Default impls
return flat behavior. Add `NavigatorNavigation` struct.
Wire location change detection in `update()`.

**Phase 11:** NavigationHost integration. Double-click on
navigable item emits `NavigateTo` (when navigation_enabled).
Escape with empty selection emits `NavigateBack`. Location
change re-queries data.

---

# 19. Acceptance Criteria

All original GridView criteria (1-13 from SPEC-HAL-310 v1)
remain valid, plus:

14. Policy struct controls all interaction axes independently
15. Allowed modes enforced — set_view_mode rejects unlisted modes
16. Single-mode policy disables mode switching
17. SelectionInteractionModel::Transactional requires explicit commit
18. View mode switching preserves selection
19. NavigatorDataSource with flat defaults = flat browser
20. Double-click on navigable item drills in via NavigationHost
21. External navigation (tree sidebar) updates Navigator content
22. Escape with no selection navigates back (if navigation enabled)
23. Location change clears selection
24. Config presets produce correct item sizes
25. Navigator paints NO item chrome — painter owns visuals
26. Details mode uses ListView with column headers
27. List mode uses basic List (compact, column-first flow)
28. Fluid fill is opt-in (`fill_width`), disabled by default;
    when enabled, item width fills the row with no residual
    gutter and never renders below `item_width`

---

# 20. Consistency Matrix (SPEC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | Preserved. Navigator in tree. Items delegate-painted. |
| B — Phase Separation | Preserved. Navigation in update(). Mode change in rebuild. Paint pure. |
| C — ID-based Identity | Preserved. Items by RowId. Locations by NavigationNodeId. |
| D — Pure Data | Preserved. DataSource is pure. CardPainter is pure rendering. |
| E — GPU-First | Preserved. Standard scene graph primitives. SDF borders (SPEC-R-022). |
| F — Sovereignty | Preserved. NavigationHost is Halcyon-owned, not OS. |

---

# 21. Relationship to Existing Code

| Component | Relationship |
|-----------|-------------|
| `DataSource` (SPEC-188) | **Extended.** `NavigatorDataSource` adds hierarchy. FROZEN contract unchanged. |
| `NavigationHost` (SPEC-228) | **Integrated.** Navigator participates on the bus. Does not own it. |
| `NavigationGuard` (SPEC-231) | **Respected.** All navigation goes through guard-gated `apply()`. |
| `OrderedSelectionState` (SPEC-135) | **Reused.** Governed by policy. Shared across view modes. |
| `SelectionInteractionModel` (SPEC-136) | **Reused.** Policy selects Immediate vs Transactional. |
| `TabularIntentPolicy` (SPEC-200) | **Pattern reference.** Navigator policy follows same composable struct pattern. |
| `ScrollArea` (SPEC-086) | **Reused.** Vertical scroll container. |
| `ListView` | **Used internally** for Details view mode. |
| `List` | **Used internally** for List view mode (compact). |
| `TabularSubstrate` | **NOT used** by grid-based modes. Used by ListView in Details mode. |
| `FlowGrid` | **NOT related.** Layout primitive, not a data browser. |
| `RoundedRect rendering` (SPEC-R-022) | **Used.** SDF pipeline for selection/focus borders. |
| `Breadcrumbs` (SPEC-220) | **Consumer composes.** Projects NavigationHost path. |
| `TreeView` (SPEC-262) | **Consumer composes.** Sidebar that shares NavigationHost. |
| `SegmentedControl` (SPEC-274) | **Consumer composes.** View mode switcher. |
