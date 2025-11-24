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
    // Root starts at absolute (0, 0) with no parent scroll
    layout_node(tree, root, constraints, theme, text_engine, 0.0, 0.0)
}

fn layout_node(
    tree: &mut WidgetTree,
    node_id: NodeId,
    constraints: Constraints,
    theme: &Theme,
    text_engine: &mut dyn TextEngine,
    parent_abs_x: f32,
    parent_abs_y: f32,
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

    // Update rect with new size (relative to parent)
    let new_rect = RectF::new(rect.x, rect.y, size.width, size.height);

    // RFC-HAL-024: Compute absolute rect from parent absolute + node relative
    let abs_rect = RectF::new(
        parent_abs_x + rect.x,
        parent_abs_y + rect.y,
        size.width,
        size.height,
    );

    // Restore widget back into tree
    tree.restore_widget(node_id, widget, new_rect);

    // Set abs_rect on the node
    if let Some(node) = tree.node_mut(node_id) {
        node.abs_rect = abs_rect;
    }

    // RFC-HAL-024: Compute child absolute position with scroll offset
    let (child_abs_x, child_abs_y) = if let Some(node) = tree.node(node_id) {
        if let Some((scroll_x, scroll_y)) = node.widget.scroll_offset() {
            // Scroll moves content upward: subtract scroll offset
            (abs_rect.x - scroll_x, abs_rect.y - scroll_y)
        } else {
            (abs_rect.x, abs_rect.y)
        }
    } else {
        (abs_rect.x, abs_rect.y)
    };

    // Now recursively layout children with updated parent absolute position
    // Note: children were already laid out by widget.layout(), but we need to
    // update their abs_rect. We do this by re-visiting them.
    for child_id in tree.children(node_id) {
        update_abs_rect(tree, child_id, child_abs_x, child_abs_y);
    }

    size
}

/// Update abs_rect for a node and its children (post-layout pass)
fn update_abs_rect(tree: &mut WidgetTree, node_id: NodeId, parent_abs_x: f32, parent_abs_y: f32) {
    // Get node's relative rect and compute absolute
    let (abs_rect, scroll_offset) = if let Some(node) = tree.node(node_id) {
        let abs_rect = RectF::new(
            parent_abs_x + node.rect.x,
            parent_abs_y + node.rect.y,
            node.rect.width,
            node.rect.height,
        );
        let scroll_offset = node.widget.scroll_offset();
        (abs_rect, scroll_offset)
    } else {
        return;
    };

    // Set abs_rect on the node
    if let Some(node) = tree.node_mut(node_id) {
        node.abs_rect = abs_rect;
    }

    // Compute child absolute position with scroll offset
    let (child_abs_x, child_abs_y) = if let Some((scroll_x, scroll_y)) = scroll_offset {
        (abs_rect.x - scroll_x, abs_rect.y - scroll_y)
    } else {
        (abs_rect.x, abs_rect.y)
    };

    // Recursively update children
    for child_id in tree.children(node_id) {
        update_abs_rect(tree, child_id, child_abs_x, child_abs_y);
    }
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

    // RFC-HAL-024: Paint uses abs_rect from layout (no parent position needed)
    paint_node(root, &mut ctx);

    scene_builder.build()
}

/// THE HALCYON COORDINATE MODEL - SPEC Section 3
/// RFC-HAL-024: Uses abs_rect from layout (authoritative)
fn paint_node(node_id: NodeId, ctx: &mut PaintCtx) {
    // Get node
    let node = match ctx.tree.node(node_id) {
        Some(n) => n,
        None => return,
    };

    // RFC-HAL-024: Use abs_rect directly from layout (authoritative)
    let abs_rect = node.abs_rect;

    // Get children before calling widget.paint (to avoid borrow conflicts)
    let children = ctx.tree.children(node_id);

    // Check if widget needs clipping for its children
    let clip_bounds = if let Some(node) = ctx.tree.node(node_id) {
        node.widget.clip_bounds()
    } else {
        None
    };

    // SPEC Section 6: Call widget.paint with ABSOLUTE rect
    // Widget must paint ONLY itself, NOT its children
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint(ctx, abs_rect, &children);
    }

    // SPEC Section 5: Paint traversal applies clipping, not widgets
    // If widget needs clipping, wrap children in a clip node
    if let Some(clip_rect) = clip_bounds {
        // Convert relative clip bounds to absolute coordinates
        let abs_clip = RectF::new(
            abs_rect.x + clip_rect.x,
            abs_rect.y + clip_rect.y,
            clip_rect.width,
            clip_rect.height,
        );
        ctx.scene.begin_clip(abs_clip);
    }

    // SPEC Section 3: Recursively paint children
    // Children already have their abs_rect computed with scroll offsets applied
    for child_id in children {
        paint_node(child_id, ctx);
    }

    // End clipping if we started it
    if clip_bounds.is_some() {
        ctx.scene.end_clip();
    }

    // Paint overlay elements (e.g., scrollbars) after children
    if let Some(node) = ctx.tree.node(node_id) {
        node.widget.paint_overlay(ctx, abs_rect);
    }
}
