//! TreeView smoke tests (RFC-HAL-259)
//!
//! Validates that TreeView is driven by HierarchicalTabularSubstrate
//! and correctly exposes tree state via engine composition.

#![cfg(test)]

use crate::engines::hierarchical::NodeMeta;
use crate::widgets::tabular_view::column::{Column, ColumnModel};
use crate::widgets::tree_view::TreeView;

/// Build a simple 3-node tree: root(0) → child(1), child(2).
fn build_simple_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            parent_index: None,
            depth: 0,
            has_children: true,
        },
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: false,
        },
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: false,
        },
    ]
}

/// Build a deeper tree: root(0) → child(1) → grandchild(2).
fn build_deep_tree() -> Vec<NodeMeta> {
    vec![
        NodeMeta {
            parent_index: None,
            depth: 0,
            has_children: true,
        },
        NodeMeta {
            parent_index: Some(0),
            depth: 1,
            has_children: true,
        },
        NodeMeta {
            parent_index: Some(1),
            depth: 2,
            has_children: false,
        },
    ]
}

fn make_tree_view(nodes: Vec<NodeMeta>) -> TreeView {
    let mut tv = TreeView::new();
    tv.set_tree_data(nodes);
    let mut model = ColumnModel::new();
    model.push(Column::new(400.0));
    tv.set_columns(model);
    tv
}

// =============================================================================
// Construction
// =============================================================================

#[test]
fn test_treeview_construction() {
    let tv = TreeView::new();
    assert_eq!(tv.visible_row_count(), 0);
    assert_eq!(tv.revision(), 0);
}

#[test]
fn test_treeview_set_tree_data_bumps_revision() {
    let mut tv = TreeView::new();
    let r0 = tv.revision();
    tv.set_tree_data(build_simple_tree());
    assert!(tv.revision() > r0);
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
