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

    paint_node(root, &mut ctx);

    scene_builder.build()
}

fn paint_node(node_id: NodeId, ctx: &mut PaintCtx) {
    // Extract data we need before calling paint to avoid borrow conflicts
    let (rect, children) = {
        let node = match ctx.tree.node(node_id) {
            Some(n) => n,
            None => return,
        };
        let rect = node.rect;
        let children = ctx.tree.children(node_id);
        (rect, children)
    };

    // Call paint with children slice
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint(ctx, rect, &children);
    }

    // Paint children in z-order
    let mut sorted_children = children;
    sorted_children
        .sort_by_key(|&child_id| ctx.tree.node(child_id).map(|n| n.z_order).unwrap_or(0));

    for child_id in sorted_children {
        paint_node(child_id, ctx);
    }
}
