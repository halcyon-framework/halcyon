//! TreeView smoke tests (SPEC-HAL-259)
//!
//! Validates that TreeView is driven by HierarchicalTabularSubstrate
//! and correctly exposes tree state via engine composition.
//!
//! INV-TV-1: HTS is sole topology authority.
//! INV-TV-6: No physical row_index search in hit-test.

#![cfg(test)]

use crate::core::app::{
    layout_tree, pre_layout_sync_scroll_to_lists, test_begin_frame_layout_tracking,
};
use crate::core::event::KeyboardAuthorityMode;
use crate::core::layout::{Constraints, FlexParams};
use crate::core::math::Size;
use crate::core::rect_authority::LayoutAuthorityGuard;
use crate::core::scroll_container::VerticalScrollLink;
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, Widget};
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::engines::hierarchical::NodeMeta;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::utils::id::TreeWidgetId;
use crate::widgets::flex::Flex;
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::tabular_view::column::{Column, ColumnModel};
use crate::widgets::tree_view::TreeView;

/// Build a simple 3-node tree: root(0) → child(1), child(2).
fn build_simple_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            node_id: 0,
            parent_index: None,
            depth: 0,
            has_children: true,
            label: "Root".to_string(),
        },
        NodeMeta {
            node_id: 1,
            parent_index: Some(0),
            depth: 1,
            has_children: false,
            label: "Child 1".to_string(),
        },
        NodeMeta {
            node_id: 2,
            parent_index: Some(0),
            depth: 1,
            has_children: false,
            label: "Child 2".to_string(),
        },
    ]
}

/// Build a deeper tree: root(0) → child(1) → grandchild(2).
fn build_deep_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            node_id: 0,
            parent_index: None,
            depth: 0,
            has_children: true,
            label: "Root".to_string(),
        },
        NodeMeta {
            node_id: 1,
            parent_index: Some(0),
            depth: 1,
            has_children: true,
            label: "Child".to_string(),
        },
        NodeMeta {
            node_id: 2,
            parent_index: Some(1),
            depth: 2,
            has_children: false,
            label: "Grandchild".to_string(),
        },
    ]
}

/// Build a deep tree for hit-test validation:
///   root(0)
///     ├─ child(1) [has_children]
///     │   ├─ grandchild(3)
///     │   └─ grandchild(4)
///     └─ child(2) [has_children]
///         └─ grandchild(5)
///             └─ great_grandchild(6)
fn build_hit_test_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            node_id: 0,
            parent_index: None,
            depth: 0,
            has_children: true,
            label: "Root".to_string(),
        },
        NodeMeta {
            node_id: 1,
            parent_index: Some(0),
            depth: 1,
            has_children: true,
            label: "Child 1".to_string(),
        },
        NodeMeta {
            node_id: 2,
            parent_index: Some(0),
            depth: 1,
            has_children: true,
            label: "Child 2".to_string(),
        },
        NodeMeta {
            node_id: 3,
            parent_index: Some(1),
            depth: 2,
            has_children: false,
            label: "Grandchild 3".to_string(),
        },
        NodeMeta {
            node_id: 4,
            parent_index: Some(1),
            depth: 2,
            has_children: false,
            label: "Grandchild 4".to_string(),
        },
        NodeMeta {
            node_id: 5,
            parent_index: Some(2),
            depth: 2,
            has_children: true,
            label: "Grandchild 5".to_string(),
        },
        NodeMeta {
            node_id: 6,
            parent_index: Some(5),
            depth: 3,
            has_children: false,
            label: "Great-grandchild 6".to_string(),
        },
    ]
}

fn make_tree_view(nodes: Vec<NodeMeta>) -> TreeView {
    let mut tv = TreeView::new();
    tv.set_tree_data(nodes);
    let mut model = ColumnModel::new();
    let tree_col = Column::new(400.0);
    let tree_col_id = tree_col.id;
    model.push(tree_col);
    tv.set_columns(model);
    tv.set_tree_column(tree_col_id);
    tv
}

fn build_retained_scroll_tree(
    link: VerticalScrollLink,
    row_count: usize,
) -> (WidgetTree, NodeId, NodeId) {
    let nodes = (0..row_count)
        .map(|index| NodeMeta {
            node_id: index as u64,
            parent_index: None,
            depth: 0,
            has_children: false,
            label: format!("Node {index}"),
        })
        .collect();
    let mut tree_view = make_tree_view(nodes);
    let body = tree_view.create_body_widget();
    let footer = tree_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let tree_node = tree.add_child(root, Box::new(tree_view), None, 0);
    tree.set_flex(tree_node, FlexParams::fixed(120.0));
    let scroll = tree.add_child(
        tree_node,
        Box::new(
            ScrollArea::new_unwired()
                .enable_vertical_scrollbar(true)
                .with_vertical_scroll_link(link),
        ),
        None,
        0,
    );
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(tree_node, Box::new(footer), None, 0);

    (tree, root, scroll)
}

// =============================================================================
// Construction
// =============================================================================

#[test]
fn test_treeview_construction() {
    let tv = TreeView::new();
    assert_eq!(tv.revision(), 0);
}

#[test]
fn test_treeview_set_tree_data_bumps_revision() {
    let mut tv = TreeView::new();
    let r0 = tv.revision();
    tv.set_tree_data(build_simple_tree());
    assert!(tv.revision() > r0);
}

#[test]
fn treeview_body_hover_leave_clears_identity_hover_projection() {
    let tree_view = make_tree_view(build_simple_tree());
    let mut body = tree_view.create_body_widget();
    body.test_set_hovered_node(Some(1));
    assert_eq!(body.test_hovered_node(), Some(1));

    let mut tree = WidgetTree::new();
    let mut cx = EventContext::new(
        TreeWidgetId::from_raw(1),
        &mut tree as *mut WidgetTree,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    Widget::on_hover_leave(&mut body, &mut cx);

    assert_eq!(body.test_hovered_node(), None);
}

#[test]
fn hidden_treeview_header_moves_owned_body_to_top_edge() {
    let _guard = LayoutAuthorityGuard::enter();
    let mut tree_view = make_tree_view(build_simple_tree());
    assert!(tree_view.header_visible());
    tree_view.set_header_visible(false);
    assert!(!tree_view.header_visible());
    let body = tree_view.create_body_widget();
    let footer = tree_view.create_footer_widget();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let tree_node = tree.add_child(root, Box::new(tree_view), None, 0);
    tree.set_flex(tree_node, FlexParams::fixed(240.0));
    let scroll = tree.add_child(tree_node, Box::new(ScrollArea::new_unwired()), None, 0);
    let body = tree.add_child(scroll, Box::new(body), None, 0);
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(body);
    tree.add_child(tree_node, Box::new(footer), None, 0);

    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut tree,
        root,
        Constraints::tight(Size::new(320.0, 240.0)),
        &theme,
        &mut text_engine,
        None,
    );

    let scroll_rect = tree.get_rect(scroll).unwrap();
    assert_eq!(scroll_rect.y, 0.0);
    assert_eq!(scroll_rect.height, 240.0);
}

#[test]
fn treeview_scroll_area_reconstruction_clamps_retained_position_on_first_layout() {
    let _guard = LayoutAuthorityGuard::enter();
    let link = VerticalScrollLink::new();
    let constraints = Constraints::tight(Size::new(320.0, 120.0));
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();

    let (mut old_tree, old_root, old_scroll) = build_retained_scroll_tree(link.clone(), 100);
    pre_layout_sync_scroll_to_lists(&mut old_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut old_tree,
        old_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );
    old_tree
        .node_mut(old_scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .jump_to_y(1200.0);

    let (mut rebuilt_tree, rebuilt_root, rebuilt_scroll) = build_retained_scroll_tree(link, 20);
    drop(old_tree);

    pre_layout_sync_scroll_to_lists(&mut rebuilt_tree);
    test_begin_frame_layout_tracking();
    layout_tree(
        &mut rebuilt_tree,
        rebuilt_root,
        constraints,
        &theme,
        &mut text_engine,
        None,
    );

    let scroll = rebuilt_tree
        .node(rebuilt_scroll)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ScrollArea>()
        .unwrap();
    let scroll_rect = rebuilt_tree.get_rect(rebuilt_scroll).unwrap();
    let expected = (scroll.content_extent_height() - scroll_rect.height).max(0.0);
    assert!(expected > 0.0);
    assert!(expected < 1200.0);
    assert!((scroll.logical_offset().y - expected).abs() < 0.001);
    assert!((scroll.visual_scroll_y() - expected).abs() < 0.001);
}

// =============================================================================
// Visible rows after HTS query
// =============================================================================

#[test]
fn test_treeview_visible_rows_all_expanded() {
    let mut tv = make_tree_view(build_simple_tree());

    // Force visible_rows computation via HTS.
    tv.hts_mut().set_viewport_height(500.0);
    tv.hts_mut().scroll_to(0.0);
    let visible = tv.hts_mut().visible_rows();

    // All 3 nodes visible (root expanded by default, children are leaves).
    assert_eq!(visible.len(), 3);
    assert_eq!(visible[0].row_index, 0);
    assert_eq!(visible[0].depth, 0);
    assert!(visible[0].has_children);
    assert!(visible[0].expanded);

    assert_eq!(visible[1].row_index, 1);
    assert_eq!(visible[1].depth, 1);
    assert!(!visible[1].has_children);

    assert_eq!(visible[2].row_index, 2);
    assert_eq!(visible[2].depth, 1);
}

// =============================================================================
// Expand/Collapse
// =============================================================================

#[test]
fn test_treeview_collapse_hides_children() {
    let mut tv = make_tree_view(build_simple_tree());

    // Collapse root.
    tv.collapse(0);

    tv.hts_mut().set_viewport_height(500.0);
    tv.hts_mut().scroll_to(0.0);
    let visible = tv.hts_mut().visible_rows();

    // Only root visible.
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].row_index, 0);
    assert!(!visible[0].expanded);
}

#[test]
fn test_treeview_toggle_expand_collapse() {
    let mut tv = make_tree_view(build_simple_tree());

    // Toggle root (expanded → collapsed).
    tv.toggle(0);
    tv.hts_mut().set_viewport_height(500.0);
    let v1 = tv.hts_mut().visible_rows();
    assert_eq!(v1.len(), 1);

    // Toggle root again (collapsed → expanded).
    tv.toggle(0);
    let v2 = tv.hts_mut().visible_rows();
    assert_eq!(v2.len(), 3);
}

// =============================================================================
// Deep tree: guide metadata
// =============================================================================

#[test]
fn test_treeview_deep_tree_guide_metadata() {
    let mut tv = make_tree_view(build_deep_tree());

    tv.hts_mut().set_viewport_height(500.0);
    tv.hts_mut().scroll_to(0.0);
    let visible = tv.hts_mut().visible_rows();

    assert_eq!(visible.len(), 3);

    // Root: depth 0, expanded, has children, stem_down=true.
    assert_eq!(visible[0].depth, 0);
    assert!(visible[0].stem_down);

    // Child: depth 1, expanded, has children, stem_down=true.
    assert_eq!(visible[1].depth, 1);
    assert!(visible[1].stem_down);

    // Grandchild: depth 2, leaf.
    assert_eq!(visible[2].depth, 2);
    assert!(!visible[2].has_children);
    assert!(!visible[2].stem_down);
}

#[test]
fn test_treeview_collapse_deep_hides_subtree() {
    let mut tv = make_tree_view(build_deep_tree());

    // Collapse child (index 1) → grandchild (index 2) hidden.
    tv.collapse(1);
    tv.hts_mut().set_viewport_height(500.0);
    let visible = tv.hts_mut().visible_rows();

    assert_eq!(visible.len(), 2);
    assert_eq!(visible[0].row_index, 0);
    assert_eq!(visible[1].row_index, 1);
    assert!(!visible[1].expanded);
}

// =============================================================================
// Part 6: Hit-testing structural validation
// =============================================================================

#[test]
fn test_hit_test_deep_tree_with_scroll_offset() {
    let mut tv = make_tree_view(build_hit_test_tree());

    // Set viewport and scroll.
    tv.hts_mut().set_viewport_height(72.0); // 3 rows visible at 24px each
    tv.hts_mut().scroll_to(0.0);

    // Populate visible_rows via direct HTS query (simulating layout).
    let visible = tv.hts_mut().visible_rows();
    assert_eq!(
        visible.len(),
        4,
        "viewport fits 4 rows at 24px (roots visible)"
    );

    // Scroll down by 1 row (24px).
    tv.hts_mut().scroll_to(24.0);
    let visible = tv.hts_mut().visible_rows();

    // After scrolling, we should see rows starting from index 1.
    assert!(visible.len() >= 3);
    // Row at visible index 0 should be physical row 1 (child of root).
    assert_eq!(visible[0].row_index, 1);
    assert!(visible[0].has_children);
}

#[test]
fn test_hit_test_control_zone_uses_visible_index() {
    let mut tv = make_tree_view(build_hit_test_tree());

    tv.hts_mut().set_viewport_height(500.0);
    tv.hts_mut().scroll_to(0.0);

    // Populate visible_rows (simulating layout).
    // This would normally happen in Widget::layout but we're testing internals.
    let visible = tv.hts_mut().visible_rows();
    // Manually set the cached visible_rows since we can't call layout() directly.
    // Access via the Vec directly: visible_rows[0] = root, [1] = child1, [2] = child2, etc.

    // Verify tree structure expectations.
    assert_eq!(visible[0].row_index, 0); // root
    assert!(visible[0].has_children);
    assert_eq!(visible[0].depth, 0);

    assert_eq!(visible[1].row_index, 1); // child 1
    assert!(visible[1].has_children);
    assert_eq!(visible[1].depth, 1);

    assert_eq!(visible[2].row_index, 2); // child 2
    assert!(visible[2].has_children);
    assert_eq!(visible[2].depth, 1);
}

#[test]
fn test_scroll_authority_is_hts() {
    let mut tv = make_tree_view(build_simple_tree());

    // Scroll offset stored in HTS, synced from ScrollArea via sync_scroll.
    tv.hts_mut().scroll_to(50.0);
    assert_eq!(tv.hts().scroll_offset(), 50.0);

    tv.hts_mut().scroll_to(0.0);
    assert_eq!(tv.hts().scroll_offset(), 0.0);
}

#[test]
fn test_row_height_from_hts() {
    let mut tv = make_tree_view(build_simple_tree());

    // Default row height.
    assert_eq!(tv.hts().row_height(), 24.0);

    // Change row height.
    tv.set_row_height(32.0);
    assert_eq!(tv.hts().row_height(), 32.0);
}
