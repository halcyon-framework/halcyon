// =============================================================================
// Tree ↔ ListView Projection Contract Tests (White-Box)
// =============================================================================
//
// Verifies TreeRowProvider trait and TreeListProjection adapter.
//
// Categories:
// 1. TreeRowProvider accessor correctness
// 2. Smoke: Tree projection → TabularSubstrate row population + tree metadata
// =============================================================================

use std::collections::HashMap;

use crate::model::tree::Tree;
use crate::model::tree_row_provider::{TreeListProjection, TreeRowProvider};
use crate::model::tree_types::{TreeAdapter, TreeNodeId};
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::row::RowId;
use crate::widgets::tabular_view::tree::TreeNodeMeta;

// =============================================================================
// Test Adapter (same shape as tree.rs tests)
// =============================================================================

struct TestAdapter {
    roots: Vec<TreeNodeId>,
    children_map: HashMap<TreeNodeId, Vec<TreeNodeId>>,
    rev: u64,
}

impl TestAdapter {
    fn new() -> Self {
        Self {
            roots: Vec::new(),
            children_map: HashMap::new(),
            rev: 1,
        }
    }

    fn add_root(&mut self, id: TreeNodeId) {
        self.roots.push(id);
    }

    fn add_child(&mut self, parent: TreeNodeId, child: TreeNodeId) {
        self.children_map.entry(parent).or_default().push(child);
    }
}

impl TreeAdapter for TestAdapter {
    fn roots(&self) -> &[TreeNodeId] {
        &self.roots
    }

    fn children(&self, node: TreeNodeId) -> &[TreeNodeId] {
        self.children_map.get(&node).map_or(&[], |v| v.as_slice())
    }

    fn revision(&self) -> u64 {
        self.rev
    }
}

// =============================================================================
// Helpers
// =============================================================================

fn n(id: u64) -> TreeNodeId {
    TreeNodeId::from_raw(id)
}

/// Build a standard test tree:
///   root(1)
///     ├─ child_a(2)
///     │   ├─ grandchild_1(4)
///     │   └─ grandchild_2(5)
///     └─ child_b(3)
///         └─ grandchild_3(6)
fn build_tree() -> TestAdapter {
    let mut a = TestAdapter::new();
    a.add_root(n(1));
    a.add_child(n(1), n(2));
    a.add_child(n(1), n(3));
    a.add_child(n(2), n(4));
    a.add_child(n(2), n(5));
    a.add_child(n(3), n(6));
    a
}

/// Convert a TreeListProjection into (Vec<RowId>, Vec<TreeNodeMeta>)
/// suitable for TabularSubstrate population.
///
/// Maps TreeNodeId → RowId via raw value identity.
/// Computes parent_index by backward depth walk in the projection.
fn materialize_for_substrate(provider: &dyn TreeRowProvider) -> (Vec<RowId>, Vec<TreeNodeMeta>) {
    let count = provider.row_count();
    let mut row_ids = Vec::with_capacity(count);
    let mut metas = Vec::with_capacity(count);

    for i in 0..count {
        let node_id = provider.node_id_at(i);
        let depth = provider.depth_at(i);

        row_ids.push(RowId::from_raw(node_id.raw()));

        let parent_index = if depth == 0 {
            None
        } else {
            let target_depth = depth - 1;
            (0..i).rev().find(|&j| provider.depth_at(j) == target_depth)
        };

        metas.push(TreeNodeMeta {
            parent_index,
            depth: depth as u32,
            expanded: provider.is_expanded(i),
            has_children: provider.is_expandable(i),
        });
    }

    (row_ids, metas)
}

// =============================================================================
// 1. TreeRowProvider accessor correctness
// =============================================================================

#[test]
fn provider_initial_collapsed_tree() {
    // Tree starts with only roots visible (nothing expanded).
    let tree = Tree::new(build_tree());
    let proj = TreeListProjection::new(&tree);

    assert_eq!(proj.row_count(), 1);
    assert_eq!(proj.node_id_at(0), n(1));
    assert_eq!(proj.depth_at(0), 0);
    assert!(proj.is_expandable(0)); // root has children
    assert!(!proj.is_expanded(0)); // starts collapsed
    assert_eq!(proj.row_index_of(n(1)), Some(0));
    assert_eq!(proj.row_index_of(n(2)), None); // not visible
}

#[test]
fn provider_after_expand_root() {
    let mut tree = Tree::new(build_tree());
    tree.expand(n(1));
    let proj = TreeListProjection::new(&tree);

    assert_eq!(proj.row_count(), 3); // root + child_a + child_b
    assert_eq!(proj.node_id_at(0), n(1));
    assert_eq!(proj.node_id_at(1), n(2));
    assert_eq!(proj.node_id_at(2), n(3));

    assert_eq!(proj.depth_at(0), 0);
    assert_eq!(proj.depth_at(1), 1);
    assert_eq!(proj.depth_at(2), 1);

    assert!(proj.is_expanded(0)); // root expanded
    assert!(!proj.is_expanded(1)); // child_a collapsed
    assert!(!proj.is_expanded(2)); // child_b collapsed

    assert!(proj.is_expandable(1)); // child_a has children
    assert!(proj.is_expandable(2)); // child_b has children

    assert_eq!(proj.row_index_of(n(1)), Some(0));
    assert_eq!(proj.row_index_of(n(2)), Some(1));
    assert_eq!(proj.row_index_of(n(3)), Some(2));
    assert_eq!(proj.row_index_of(n(4)), None); // not visible
}

#[test]
fn provider_fully_expanded() {
    let mut tree = Tree::new(build_tree());
    tree.expand_all(n(1));
    let proj = TreeListProjection::new(&tree);

    assert_eq!(proj.row_count(), 6);
    // DFS pre-order: 1, 2, 4, 5, 3, 6
    assert_eq!(proj.node_id_at(0), n(1));
    assert_eq!(proj.node_id_at(1), n(2));
    assert_eq!(proj.node_id_at(2), n(4));
    assert_eq!(proj.node_id_at(3), n(5));
    assert_eq!(proj.node_id_at(4), n(3));
    assert_eq!(proj.node_id_at(5), n(6));

    // Depths
    assert_eq!(proj.depth_at(2), 2); // grandchild_1
    assert_eq!(proj.depth_at(5), 2); // grandchild_3

    // Leaves are not expandable
    assert!(!proj.is_expandable(2)); // grandchild_1
    assert!(!proj.is_expandable(3)); // grandchild_2

    // Leaves not expanded
    assert!(!proj.is_expanded(2));
    assert!(!proj.is_expanded(3));
}

// =============================================================================
// 2. Smoke: Tree projection → TabularSubstrate
// =============================================================================

#[test]
fn smoke_tree_projection_feeds_tabular_substrate() {
    // Build tree, expand root.
    let mut tree = Tree::new(build_tree());
    tree.expand(n(1));

    let proj = TreeListProjection::new(&tree);
    assert_eq!(proj.row_count(), 3);

    // Materialize for substrate.
    let (row_ids, metas) = materialize_for_substrate(&proj);

    assert_eq!(row_ids.len(), 3);
    assert_eq!(metas.len(), 3);

    // Populate TabularSubstrate.
    let mut substrate = TabularSubstrate::new();
    for &id in &row_ids {
        substrate.add_row(id);
    }
    substrate.set_sorted_indices((0..row_ids.len()).collect());
    substrate.set_tree_metadata(metas.clone());

    // Assert: row order in substrate matches Tree projection.
    let substrate_rows = substrate.body().row_model().rows();
    assert_eq!(substrate_rows.len(), proj.row_count());
    for i in 0..proj.row_count() {
        let expected_raw = proj.node_id_at(i).raw();
        assert_eq!(substrate_rows[i].raw(), expected_raw, "Row {i} mismatch");
    }

    // Assert: tree metadata matches projection.
    let tree_proj = substrate.tree_projection();
    for i in 0..proj.row_count() {
        assert_eq!(
            tree_proj.depth(i),
            proj.depth_at(i) as u32,
            "Depth {i} mismatch"
        );
        assert_eq!(
            tree_proj.has_children(i),
            proj.is_expandable(i),
            "Expandable {i} mismatch"
        );
        assert_eq!(
            tree_proj.is_expanded(i),
            proj.is_expanded(i),
            "Expanded {i} mismatch"
        );
    }

    // Assert: parent_index correctness.
    // root(d=0) → None, child_a(d=1) → 0, child_b(d=1) → 0
    assert_eq!(metas[0].parent_index, None);
    assert_eq!(metas[1].parent_index, Some(0));
    assert_eq!(metas[2].parent_index, Some(0));
}

#[test]
fn smoke_fully_expanded_tree_feeds_substrate() {
    let mut tree = Tree::new(build_tree());
    tree.expand_all(n(1));

    let proj = TreeListProjection::new(&tree);
    let (row_ids, metas) = materialize_for_substrate(&proj);

    let mut substrate = TabularSubstrate::new();
    for &id in &row_ids {
        substrate.add_row(id);
    }
    substrate.set_sorted_indices((0..row_ids.len()).collect());
    substrate.set_tree_metadata(metas.clone());

    // DFS pre-order: 1(d0), 2(d1), 4(d2), 5(d2), 3(d1), 6(d2)
    let substrate_rows = substrate.body().row_model().rows();
    assert_eq!(substrate_rows.len(), 6);

    let expected_ids: Vec<u64> = vec![1, 2, 4, 5, 3, 6];
    for (i, &expected) in expected_ids.iter().enumerate() {
        assert_eq!(substrate_rows[i].raw(), expected, "Row {i} id mismatch");
    }

    // Parent indices for full expansion:
    // 1(None), 2(0), 4(1), 5(1), 3(0), 6(4)
    assert_eq!(metas[0].parent_index, None);
    assert_eq!(metas[1].parent_index, Some(0));
    assert_eq!(metas[2].parent_index, Some(1));
    assert_eq!(metas[3].parent_index, Some(1));
    assert_eq!(metas[4].parent_index, Some(0));
    assert_eq!(metas[5].parent_index, Some(4));
}
