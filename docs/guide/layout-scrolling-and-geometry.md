---
doc-id: halcyon-guide-layout
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-008
  - SPEC-HAL-024
  - SPEC-HAL-026
  - SPEC-HAL-267
  - SPEC-HAL-408
---

# Layout, Scrolling, and Geometry

## Keep an inspector usable in a small window

You have a toolbar, two long lists and an editor. The lists should
scroll inside their own panes. Moving the inspector to the bottom
should keep the text you typed. Test that before tuning the spacing.

Run [SplitPane](../../examples/split_pane.rs) from the native
`0.292.0-beta` source checkout at `29388647dd6dc9e5bbea177c94b09425194b16c4`
with default features. This walkthrough was checked on 2026-12-26.

~~~sh
cargo run --locked --example split_pane
~~~

### Read the layout from the parent down

A constraint tells a child how much space it may use. A child's content
can be much larger than the part you want to show. Find the place in the
tree where the visible area stops growing and scrolling should begin.

| In this example | What sets the size | What to try |
| --- | --- | --- |
| [Outer column](../../examples/split_pane.rs#L121-L139) | The toolbar is a row. The split below it has a flexible share of the column's height. | Shorten the window. The lists lose visible rows while the toolbar stays above them. |
| [Outer split](../../examples/split_pane.rs#L140-L157) | Its two children are the entire list area and the inspector. | Drag their shared divider. Both lists change width together. |
| [Inner split](../../examples/split_pane.rs#L142-L146) | It divides the list area vertically. | Move this divider. Only the two list heights should change. |
| [Scroll areas](../../examples/split_pane.rs#L65-L119) | Each scroll area displays a portion of one content column. | Scroll the top list vertically. Narrow the lower list and scroll its wide lines horizontally. |

Spacing separates siblings. Padding reserves space inside a container's
edges. In the top list, 30 labels have 29 gaps of 8 logical units and
16 units of padding at each end. That is 264 units of vertical space
before you count the labels themselves. Adding a scrollbar to the
entire window would also move the toolbar.

### Give the primary area more room

Change just the outer `.initial_ratio(0.4)` to `.initial_ratio(0.65)`
and restart. Leave the inner `0.5` in place. With enough room, about
65% of the space left after the outer divider goes to the lists.

1. Type a distinctive word into the inspector.
2. Choose **Left**. The inspector moves to the left. The *lists* still
   receive the primary share. The ratio belongs to the first child.
3. Choose **Bottom**, drag the horizontal divider, then choose **Right**.
   The horizontal and vertical preferences are independent.
4. Choose **Collapse** and **Expand**. The same text should return.
   Inspect [the placement requests](../../examples/split_pane.rs#L160-L176).
   The buttons queue choices. During `flush_pending_actions` the screen
   reads the installed split and requests a new side and collapsed state.

The example expects its fixed installation to stay live. If your application
can replace the split, handle a refused read or placement request by
checking the current mount. A submitted request can still lose its target
before settlement.

### Diagnose a divider that jumps after resizing

There are three different numbers you can observe.

| Number | When to use it |
| --- | --- |
| Current panel width | To position content in this layout |
| Ratio reported during a drag | To preview the proposed split |
| [`preferred_ratios()`](../../src/widgets/split_pane.rs#L415-L429) | To save a settled horizontal and vertical preference |

For a concrete example, use the [drag test](../../src/tests/split_pane.rs#L351-L375).
Its panel starts with a 0.6 preference. Dragging previews a width of 422.
When the window shrinks to 400, the other pane needs 180 and the divider
needs 3. Only 217 remain. Saving that clamped width as a new preference
would change what the user sees when the window grows again.

A qualified release saves the proposal without another ratio callback.
[Escape during the drag](../../src/tests/split_pane.rs#L328-L349) restores
the earlier preference. If you recreate the split, provide its original
reset ratio before `with_preferred_ratios`. See [saving both axes](application-structure.md#keep-proportions-when-an-inspector-is-recreated).

What if neither minimum fits? In the [narrow allocation test](../../src/tests/split_pane.rs#L1079-L1097)
the width is 591, the divider takes 3 and the minima are 420 and 220.
The [size calculation](../../src/widgets/split_pane.rs#L516-L565) gives
the first child `round(588 × 420 / 640) = 386` and leaves 202 for the
second. Both panes stay inside the available space.

~~~sh
cargo test --locked --lib tests::split_pane:: -- --test-threads=1
cargo test --locked --test composition_tests split_pane_recipe
~~~

The native example compiled and the 21 split tests and three composition
tests passed on macOS arm64. The window exercise is manual.
[HAL-267](../specs/SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md)
has **draft-intent** for its general layout discussion. Sections 18–19
on placement and saved ratios and [HAL-408 section 22](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md)
on construction are **binding**. The operations used above are
**implemented** in this revision.

## Earlier geometry reference

Revision `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; two-axis tags per
SPEC-HAL-309 §7. Invalidation timing lives in
`runtime-and-frame-lifecycle.md` §5-§6; this document covers the geometry
contracts themselves.

## 1. Coordinate Authority

SPEC-HAL-024 is the single coordinate authority — `Status: Stable`,
`Implementation: Complete`, and it "supersedes all coordinate-related
content in SPEC-HAL-001…011"
[authority: binding — SPEC-HAL-024:1-10]. Read it before writing any
geometry code; older SPECs' coordinate prose is superseded by declaration.
Layout and paint purity is constitutional
[authority: binding — SPEC-HAL-002 §4.7], and ephemeral layout structures
must not be retained across phases [authority: binding — SPEC-HAL-002 §3.9].

## 2. The Layout Protocol

`Widget::layout(cx, constraints, children) -> LayoutResult`
[implementation: implemented — `src/core/widget/mod.rs:2067-2072`].

- `Constraints { min_width, max_width, min_height, max_height }`
  [implementation: implemented — `src/core/layout.rs:106-111`].
- `LayoutResult` (SPEC-HAL-086 Stage 2/5)
  [implementation: implemented — `src/core/layout.rs:24-33`]:
  - `size` — final rendered size, respects constraints;
  - `content_size` — natural content size, may overflow `size`;
  - `viewport_size: Option<Size>` — scroll containers only;
  - `scroll_offset: Option<(f32, f32)>` — scroll containers only.
  Non-scroll widgets: `content_size == size`, scroll fields `None`
  (`LayoutResult::new`, `:38-40`; `LayoutResult::fit` per
  `src/core/widget/mod.rs:2065`).
- Flex participation is tree-side state: `WidgetTree::set_flex/get_flex`
  (`FlexParams`), plus `set_overflow(OverflowMode)`,
  `set_layout_scroll_offset`, `set_absolute_xy`, `set_rect/get_rect`
  [implementation: implemented — `src/core/widget_tree.rs:951-1053`].
- `Widget::layout_axis()` exposes a widget's primary axis where meaningful
  [implementation: implemented — `src/core/widget/mod.rs:2330`].

In-frame ordering around layout is engine law (SPEC-HAL-131A/C): pre-layout
scroll sync → `layout_tree` → input projections → scroll-anchor resolution
→ focus reveal → list scroll sync → `paint_tree`
[implementation: implemented — `src/core/app.rs:1665-1677`].

## 3. Dirty Rules

SPEC-HAL-026 (`Status: Final`) owns re-layout rules; the five-rule model —
constraint change, internal state change, child size change, upward
propagation once per frame, window resize dirties the root
[authority: binding — SPEC-HAL-026:5, :192-218]. SPEC-HAL-354 extends it:
layout dirtiness is not a value-refresh signal; the update-phase triage is
implemented at `src/core/app.rs:1261-1276`
[authority: binding — SPEC-HAL-026:8 | implementation: implemented].
Widget-side entry points: `UpdateContext::invalidate_layout` /
`invalidate_paint` / `invalidate_paint_subtree`
[implementation: implemented — `src/core/widget/mod.rs:1980-1994`].

## 4. Scrolling

### 4.1 ScrollContainer — the shared state machine

Every scrollable widget owns a `ScrollContainer`
[implementation: implemented — `src/core/scroll_container.rs:35-55`]:
`content_size`, `viewport_size`, and a dual offset —
`scroll_offset_target` (logical, precise, clamped) vs
`scroll_offset_visual` (smoothed, for rendering) (SPEC-HAL-086 Stage 3).
The unified input pipeline (Stage 4/12): wheel updates the target via
`scroll_by`; scrollbar drag pushes absolute positions; the frame loop calls
`update_visual()` every frame; both modes interpolate
(`NORMAL_LERP = 0.25`, `DRAG_LERP = 0.5`) so motion is frame-driven and
independent of pointer event frequency
[implementation: implemented — `src/core/scroll_container.rs:10-33`,
`ScrollInputMode`].

### 4.2 Widget-trait scroll seams

`scroll_offset()`, `scroll_container()/scroll_container_mut()`,
`wants_scroll()`, `needs_viewport_constraint()`, `sync_scroll()`,
`take_requested_scroll_y()`, `has_pending_anchor_resolution()`,
`height_stable()` [implementation: implemented —
`src/core/widget/mod.rs:2160-2254`]. The tree mirrors several for
traversal-time queries (`src/core/widget_tree.rs:1000-1016`).

### 4.3 ScrollArea law

"ScrollArea is a fixed-width container. It fills all available cross-axis
space provided by its parent. Children never influence ScrollArea's width.
Scrollbars always align to ScrollArea.rect" — stated as the binding header
of both the layout and widget-system SPECs
[authority: binding-as-declared — SPEC-HAL-008:4-8, SPEC-HAL-010:3-7].

### 4.4 Scroll anchoring

Layout-scroll anchoring is tree-owned: `scroll_anchor_nodes`,
`begin_layout_scroll_anchor(anchor, affected_region, intent)`, resolved
post-layout in the pipeline (§2 step "scroll anchors")
[implementation: implemented — `src/core/widget_tree.rs:231`, `:643-676`,
`:716-721`].

### 4.5 Horizontal scroll continuity (composite widgets)

Composite tabular widgets keep header/footer horizontally aligned with a
body that scrolls inside a ScrollArea via a shared
`HorizontalScrollLink` plus a resize-time freeze flag
(`Rc<Cell<bool>>`) — both live in the composite's core state
[implementation: implemented — `src/widgets/list_view/core.rs:162-165`;
mechanism detail in `tabular-and-hierarchical-views.md` §4].

## 5. Geometry Ownership Rules (what not to cross)

- Column geometry in tabular views belongs exclusively to the
  ColumnGeometryEngine; scroll state must not influence geometry
  resolution; geometry resolves exactly once per layout pass and is
  epoch-versioned — stale reads are illegal and panic in debug builds
  [implementation: implemented —
  `src/engines/column_geometry/mod.rs:8-17`, INVARIANT-1..7].
- Overlay/compositor layers never mutate widget geometry
  (INV-COMP-N01/N02, `src/compositor/mod.rs:27-28`).
- Persistent access to ephemeral layout structures is a constitutional
  poison [authority: binding — SPEC-HAL-002 §3.9].

## 6. Statuses To Keep In Mind

SPEC-HAL-008 and SPEC-HAL-010 are draft-era documents with binding header
laws (§4.3) — treat their body prose as intent and verify against
`src/core/layout.rs` / live widgets before relying on details
[authority: mixed — header law vs draft body; recorded for audit].
SPEC-HAL-024 and SPEC-HAL-026 are the firm ground (§1, §3).
