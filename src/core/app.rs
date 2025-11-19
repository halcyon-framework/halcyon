use crate::core::layout::Constraints;
use crate::core::scene::{SceneBuilder, SceneGraph};
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::widget::{LayoutCtx, PaintCtx};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::utils::math::{RectF, Size};

/// Perform layout on the entire widget tree
pub fn layout_tree(
    tree: &mut WidgetTree,
    root: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> Size {
    layout_node(tree, root, constraints, theme, text_engine)
}

fn layout_node(
    tree: &mut WidgetTree,
    node_id: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> Size {
    // Take/restore pattern: temporarily extract widget from tree
    let (mut widget, children, rect) = match tree.take_widget(node_id) {
        Some(data) => data,
        None => return Size::zero(),
    };

    // Create context with mutable tree reference
    let mut ctx = LayoutCtx::new(tree, text_engine, theme);

    // Call layout with children slice
    let size = widget.layout(&mut ctx, constraints, &children);

    // Update rect with new size
    let new_rect = RectF::new(rect.x, rect.y, size.width, size.height);

    // Restore widget back into tree
    tree.restore_widget(node_id, widget, new_rect);

    size
}

/// Paint the entire widget tree into a scene graph
pub fn paint_tree(
    tree: &WidgetTree,
    root: NodeId,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
) -> SceneGraph {
    let mut scene_builder = SceneBuilder::new();
    let mut ctx = PaintCtx::new(tree, &mut scene_builder, theme, text_engine);

    // Start paint traversal from root with origin at (0, 0)
    paint_node(root, &mut ctx, 0.0, 0.0);

    scene_builder.build()
}

/// THE HALCYON COORDINATE MODEL - SPEC Section 3
/// This is THE ONLY place that computes absolute coordinates
fn paint_node(node_id: NodeId, ctx: &mut PaintCtx, parent_abs_x: f32, parent_abs_y: f32) {
    // Get node's relative rect and children
    let node = match ctx.tree.node(node_id) {
        Some(n) => n,
        None => return,
    };

    // SPEC Section 3: Compute absolute position from parent absolute + node relative
    let abs_x = parent_abs_x + node.rect.x;
    let abs_y = parent_abs_y + node.rect.y;
    let abs_rect = RectF::new(abs_x, abs_y, node.rect.width, node.rect.height);

    // Get children before calling widget.paint (to avoid borrow conflicts)
    let children = ctx.tree.children(node_id);

    // SPEC Section 6: Call widget.paint with ABSOLUTE rect
    // Widget must paint ONLY itself, NOT its children
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint(ctx, abs_rect, &children);
    }

    // SPEC Section 3: Recursively paint children
    // Pass current node's absolute position as parent position for children
    for child_id in children {
        paint_node(child_id, ctx, abs_x, abs_y);
    }
}
