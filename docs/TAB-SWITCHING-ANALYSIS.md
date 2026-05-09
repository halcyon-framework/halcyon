# Tab Switching in Composed UIs — Analysis

## The Problem

CreateTabLayout creates a SegmentedControl + N content Flex regions.
All content regions are visible simultaneously because nothing wires
the SegmentedControl's selection to content region visibility.

## Is It an ID Problem?

Partially. The SegmentedControl needs to know WHICH content regions
to show/hide. CreateTabLayout knows the IDs (it creates both the
tab bar and the content regions), so the mapping exists at assembly
time. But IDs alone aren't enough — the mechanism for "when selection
changes, toggle visibility" doesn't exist.

## What's Missing

Three things:

### 1. Visibility Control

Halcyon widgets don't have a generic `visible` property that
composition can toggle. Widgets are either in the tree (visible)
or not. To hide a content region, you'd either:

- **Remove it from the tree** (destructive — loses content)
- **Add a `visible` flag to WidgetNode** (non-destructive — node
  stays in tree, layout skips it, paint skips it)
- **Use zero-size layout** (hack — collapse to 0px height)

The clean solution is a `visible` flag on WidgetNode. Layout
and paint skip nodes where `visible == false`. The node and its
subtree remain in the tree, ready to be shown again.

### 2. Wiring Mechanism

Something needs to say: "when SegmentedControl 74 changes selection
to index N, set content region content_ids[N] visible and hide all
others."

Options:

**A. Assembly-time wiring (engine-side)**
CreateTabLayout stores the mapping (tab_bar_id → content_ids) in
the SegmentedControl widget or in a TabController component. The
SegmentedControl's on_selection_changed handler consults the mapping
and toggles visibility. This is self-contained — no external agent
involvement at runtime.

**B. Event-driven wiring (agent-side)**
The agent server emits SelectionChanged events. Tower/agent receives
them and sends SetVisible commands back. This creates a roundtrip
for every tab click — too slow and fragile.

**C. Binding system**
A declarative binding: `Bind { source: widget_74.selected_index,
target: [widget_77.visible, widget_80.visible, widget_83.visible],
rule: "show_one" }`. The engine evaluates bindings during the
deferred mutation phase. This is the most powerful but most complex.

**Recommendation: Option A** — engine-side wiring at assembly time.
CreateTabLayout already creates both the SegmentedControl and the
content regions. It should wire them internally so tab switching
works without any external involvement.

### 3. Implementation Path

1. Add `pub visible: bool` to WidgetNode (default: true)
2. Layout: skip nodes where `visible == false` (assign zero size)
3. Paint: skip nodes where `visible == false`
4. Add `SetVisible { widget_id, visible: bool }` composition action
5. CreateTabLayout: after creating content regions, set all except
   index 0 to `visible = false`
6. SegmentedControl: on selection change, find sibling content
   regions via the stored mapping, toggle visibility
7. Add a `TabWiring` struct stored on the assembly root that maps
   tab_bar_id → Vec<content_node_id>

Step 6 is the key: the SegmentedControl needs to mutate sibling
visibility. This is a controlled form of cross-widget mutation —
it happens through the deferred mutation queue (Constitution §3.7),
not directly. The SegmentedControl emits a `TabSelectionChanged`
intent, and the engine's deferred mutation handler toggles visibility.

## Wireframe Mode Consideration

FORBID-321-1 says wireframes show all views simultaneously.
The visibility wiring should be opt-in or mode-dependent:
- Wireframe mode: all content regions visible (current behavior)
- Runtime mode: tab switching active

The `visible` flag gives us this naturally: wireframe mode
doesn't set any content regions to hidden.
