# RFC-HAL-087: Widget Identity Model

## Status: Stage 2 Implemented

## Problem Statement

Widget identity was non-invariant due to two separate ID systems:

1. **Tree-managed IDs** (`Node.id`) - allocated by `alloc_widget_id()` in `add_child()`
2. **Widget-internal IDs** (`widget.id()`) - allocated by `WidgetId::new()` in widget constructors

The `restore_widget` function previously mutated `node.id` to match `widget.id()`, corrupting the `id_to_node` mapping. Scrollbar SceneNodes were emitting widget-internal IDs, which couldn't be resolved back through `id_to_node`.

**Result**: Hit-test produced IDs that could not be resolved, event paths were empty, scrolling/scrollbars broke.

## Target Model

### Invariants

1. **Tree-managed WidgetId is the only ID used by engine core systems**:
   - Event routing (`EventRouter`)
   - Hit-testing (`WidgetTree::hit_test`)
   - Scene graph overlay nodes (`SceneNode::ScrollbarV/H`)
   - Pointer capture (`PointerCapture`)
   - Focus management (`FocusManager`)
   - `id_to_node` mapping

2. **Widget-internal IDs are opaque/local**:
   - They **must not** be used to look up nodes in the tree
   - They **must not** be used in SceneNodes that need resolution via `id_to_node`
   - They exist only for widget-internal bookkeeping

3. **`Node.id` is stable for the lifetime of the node**:
   - Set once in `add_child()` / `create_root()`
   - Never modified afterward
   - `restore_widget` replaces widget + rect, **never** changes `Node.id`

4. **Any API producing an engine-level WidgetId gets it from the tree, not from the widget**:
   - `paint_overlay` receives `tree_widget_id` from the paint traversal
   - Scene nodes store the tree-managed ID, not `widget.id()`

## Implementation

### Stage 1 (Implemented)

#### 1. `restore_widget` Semantics (widget_tree.rs)
```rust
pub fn restore_widget(&mut self, node_id: NodeId, widget: Box<dyn Widget>, rect: RectF) {
    if let Some(node) = self.nodes.get_mut(node_id.0).and_then(|n| n.as_mut()) {
        // RFC-HAL-087: widget.id() often differs from node.id - this is expected
        // The tree-managed ID (node.id) is the source of truth
        node.widget = widget;
        node.rect = rect;
        // node.id is NOT modified
    }
}
```

#### 2. `paint_overlay` Receives Tree-Managed ID (widget.rs, app.rs)
```rust
// Widget trait
fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: WidgetId);

// app.rs paint traversal
if let Some(node) = cx.tree.node(node_id) {
    let tree_widget_id = node.id;  // Tree-managed ID
    node.widget.paint_overlay(cx, abs_rect, tree_widget_id);
}
```

#### 3. Scrollbar Scene Nodes Use Tree IDs (scroll_area.rs)
```rust
fn paint_scrollbars(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: WidgetId) {
    // Uses tree_widget_id, NOT self.id
    cx.scene.push_scrollbar_v(abs_hit, rect, tree_widget_id);
    cx.scene.push_scrollbar_h(abs_hit, rect, tree_widget_id);
}
```

#### 4. Debug Assertions in Event Routing (event_router.rs)
```rust
// After hit_test, verify ID is resolvable
#[cfg(debug_assertions)]
if tree.find_node_by_widget_id(target_id).is_none() {
    tracing::error!(
        "RFC-HAL-087 VIOLATION: hit_test returned WidgetId({:?}) not in id_to_node!",
        target_id.0
    );
}
```

### Files Modified

| File | Changes |
|------|---------|
| `src/core/widget_tree.rs` | `restore_widget` documentation + debug assertion |
| `src/core/widget.rs` | `paint_overlay` signature with `tree_widget_id` |
| `src/core/app.rs` | Pass `node.id` to `paint_overlay` |
| `src/core/event_router.rs` | Debug assertions for resolvable IDs |
| `src/widgets/scroll_area.rs` | Use `tree_widget_id` for scene nodes |

### Stage 2 (Implemented): Enforcement Hooks

Active runtime verification that prevents incorrect WidgetId usage.

#### 1. `verify_tree_widget_id()` - Single ID Verification
```rust
pub fn verify_tree_widget_id(&self, widget_id: WidgetId) -> bool {
    // Checks: ID in id_to_node, node exists, node.id == widget_id
    // On failure: logs error, optionally panics in strict mode
}
```

#### 2. `verify_all_nodes_consistent()` - Full Tree Verification
```rust
pub fn verify_all_nodes_consistent(&self) {
    // Validates: unique IDs, id_to_node matches node count, no stale IDs
    // Called after build_scene() in debug builds
}
```

#### 3. Guard Injection Points
- `create_root()` / `add_child()` - after creating node
- `restore_widget()` - after replacement
- `hit_test()` - before returning HitTestResult (grid + DFS paths)
- `hit_test_in_subtree()` - before returning result
- `set_overlay_hit_regions_from_scene()` - verifies all overlay IDs
- `route_pointer_event()` / `route_scroll_event()` - before build_event_path

#### 4. Strict Mode
```bash
HALCYON_STRICT_IDENTITY=1 cargo run --example flow_grid_stress_test
```
Any identity violation triggers immediate panic instead of just logging.

### Files Modified (Stage 2)

| File | Changes |
|------|---------|
| `src/core/widget_tree.rs` | `verify_tree_widget_id()`, `verify_all_nodes_consistent()`, guards |
| `src/core/event_router.rs` | Updated guards to use `verify_tree_widget_id()` |
| `src/core/app.rs` | Call `verify_all_nodes_consistent()` after `build_scene()` |

## ID System Summary

| System | Source | Used By |
|--------|--------|---------|
| Tree-managed | `alloc_widget_id()` | `id_to_node`, event routing, `Node.id`, scene overlays |
| Widget-internal | `WidgetId::new()` | `widget.id()`, internal widget logic only |

## Future Stages

- **Stage 3**: Static analysis / lint to prevent accidental widget-internal ID leakage into engine systems
- **Stage 4**: Consider unifying ID systems or making widget-internal IDs derive from tree IDs
