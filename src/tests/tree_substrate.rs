// =============================================================================
// TreeSubstrate Unit Tests (White-Box)
// =============================================================================
//
// RFC-HAL-251 / RFC-HAL-254 substrate verification.
//
// Invariants verified:
// - Projection order strictly depth-first pre-order
// - Collapse hides subtree, re-expand restores it
// - Expanded set survives ancestor collapse
// - Adapter reconciliation removes stale entries
// - row_index correctness
// - Deterministic rebuild
// - Revision increments on every rebuild
// =============================================================================

use std::collections::HashMap;

use crate::model::tree_substrate::TreeSubstrate;
use crate::model::tree_types::{ProjectedNode, TreeAdapter, TreeExpansionOp, TreeNodeId};

// =============================================================================
// Test Adapter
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

    /// Remove child from parent's children list but leave child's own
    /// children_map entry intact (creates orphan subtree).
    fn remove_child(&mut self, parent: TreeNodeId, child: TreeNodeId) {
        if let Some(children) = self.children_map.get_mut(&parent) {
            children.retain(|&c| c != child);
        }
        self.rev += 1;
    }

    fn remove_node(&mut self, id: TreeNodeId) {
        self.roots.retain(|&r| r != id);
        self.children_map.remove(&id);
        for children in self.children_map.values_mut() {
            children.retain(|&c| c != id);
        }
        self.rev += 1;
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

fn pn(id: u64, depth: u16) -> ProjectedNode {
    ProjectedNode {
        node_id: TreeNodeId::from_raw(id),
        depth,
    }
}

// =============================================================================
// 1. Empty tree
// =============================================================================

#[test]
fn empty_tree() {
    let adapter = TestAdapter::new();
    let sub = TreeSubstrate::new(adapter);

    assert!(sub.projection().is_empty());
    assert_eq!(sub.revision(), 1);
}

// =============================================================================
// 2. Single level
// =============================================================================

#[test]
fn single_level() {
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_root(n(2));
    adapter.add_root(n(3));

    let sub = TreeSubstrate::new(adapter);

    assert_eq!(sub.projection().len(), 3);
    assert_eq!(sub.projection()[0], pn(1, 0));
    assert_eq!(sub.projection()[1], pn(2, 0));
    assert_eq!(sub.projection()[2], pn(3, 0));
}

// =============================================================================
// 3. Multi-level expansion
// =============================================================================

#[test]
fn multi_level_expansion() {
    //  A
    //  └ B
    //    └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));

    let mut sub = TreeSubstrate::new(adapter);

    // Initially only A visible (collapsed).
    assert_eq!(sub.projection().len(), 1);
    assert_eq!(sub.projection()[0], pn(1, 0));

    // Expand A → B becomes visible.
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    assert_eq!(sub.projection().len(), 2);
    assert_eq!(sub.projection()[1], pn(2, 1));

    // Expand B → C becomes visible.
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
    assert_eq!(sub.projection().len(), 3);
    assert_eq!(sub.projection()[2], pn(3, 2));
}

// =============================================================================
// 4. Collapse hides subtree
// =============================================================================

#[test]
fn collapse_hides_subtree() {
    //  A
    //  └ B
    //    └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
    assert_eq!(sub.projection().len(), 3);

    // Collapse A → B and C disappear.
    sub.apply_expansion(TreeExpansionOp::Collapse(n(1)));
    assert_eq!(sub.projection().len(), 1);
    assert_eq!(sub.projection()[0], pn(1, 0));
}

// =============================================================================
// 5. Re-expansion restores subtree
// =============================================================================

#[test]
fn re_expansion_restores_subtree() {
    //  A
    //  └ B
    //    └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
    assert_eq!(sub.projection().len(), 3);

    // Collapse A.
    sub.apply_expansion(TreeExpansionOp::Collapse(n(1)));
    assert_eq!(sub.projection().len(), 1);

    // Re-expand A → B still in expanded set → C reappears.
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    assert_eq!(sub.projection().len(), 3);
    assert_eq!(sub.projection()[2], pn(3, 2));
}

// =============================================================================
// 6. Expanded set survives ancestor collapse
// =============================================================================

#[test]
fn expanded_set_survives_ancestor_collapse() {
    //  A
    //  └ B
    //    └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));

    // Collapse A. B is hidden but still in expanded set.
    sub.apply_expansion(TreeExpansionOp::Collapse(n(1)));

    assert!(!sub.is_expanded(n(1)));
    assert!(sub.is_expanded(n(2))); // Preserved despite ancestor collapse.
}

// =============================================================================
// 7. Adapter node removal reconciliation
// =============================================================================

#[test]
fn adapter_node_removal_reconciliation() {
    //  A
    //  ├ B
    //  │ └ C
    //  └ D
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));
    adapter.add_child(n(1), n(4));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
    // Projection: A(0), B(1), C(2), D(3)
    assert_eq!(sub.projection().len(), 4);

    // Remove B from adapter.
    sub.adapter_mut().remove_node(n(2));
    sub.reconcile_adapter_revision();

    // B and C gone. A still has D, so A stays expanded.
    assert_eq!(sub.projection().len(), 2);
    assert_eq!(sub.projection()[0], pn(1, 0));
    assert_eq!(sub.projection()[1], pn(4, 1));
    assert!(sub.is_expanded(n(1)));
    assert!(!sub.is_expanded(n(2)));
}

// =============================================================================
// 8. row_index correctness
// =============================================================================

#[test]
fn row_index_correctness() {
    //  A
    //  ├ B
    //  └ C
    //    └ D
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(1), n(3));
    adapter.add_child(n(3), n(4));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(3)));

    // Projection: A(0), B(1), C(2), D(3)
    assert_eq!(sub.row_index(n(1)), Some(0));
    assert_eq!(sub.row_index(n(2)), Some(1));
    assert_eq!(sub.row_index(n(3)), Some(2));
    assert_eq!(sub.row_index(n(4)), Some(3));

    // Verify invariant: projection[row_index[node]].node_id == node
    for p in sub.projection() {
        let idx = sub.row_index(p.node_id).unwrap();
        assert_eq!(sub.projection()[idx].node_id, p.node_id);
    }

    // Non-existent node returns None.
    assert_eq!(sub.row_index(n(999)), None);
}

// =============================================================================
// 9. Deterministic rebuild
// =============================================================================

#[test]
fn deterministic_rebuild() {
    let build = || {
        let mut adapter = TestAdapter::new();
        adapter.add_root(n(1));
        adapter.add_child(n(1), n(2));
        adapter.add_child(n(1), n(3));
        adapter.add_child(n(2), n(4));

        let mut sub = TreeSubstrate::new(adapter);
        sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
        sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
        sub
    };

    let sub1 = build();
    let sub2 = build();

    // Same adapter state + same expanded set → identical projection.
    assert_eq!(sub1.projection(), sub2.projection());
}

// =============================================================================
// 10. Revision increments correctly
// =============================================================================

#[test]
fn revision_increments() {
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));

    let mut sub = TreeSubstrate::new(adapter);
    let r0 = sub.revision();
    assert_eq!(r0, 1); // Initial rebuild.

    // Expansion → rebuild → revision increments.
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    let r1 = sub.revision();
    assert!(r1 > r0);

    // Collapse → rebuild → revision increments.
    sub.apply_expansion(TreeExpansionOp::Collapse(n(1)));
    let r2 = sub.revision();
    assert!(r2 > r1);

    // Reconciliation with changed adapter revision → rebuild → increments.
    sub.adapter_mut().remove_node(n(2)); // Bumps adapter revision.
    sub.reconcile_adapter_revision();
    let r3 = sub.revision();
    assert!(r3 > r2);
}

// =============================================================================
// 11. Orphan pruning
// =============================================================================

#[test]
fn orphan_pruning() {
    //  A
    //  └ B
    //    └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(2), n(3));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    sub.apply_expansion(TreeExpansionOp::Expand(n(2)));
    // Projection: A(0), B(1), C(2)
    assert_eq!(sub.projection().len(), 3);

    // Remove B as child of A, but leave B→C in children_map (orphan).
    sub.adapter_mut().remove_child(n(1), n(2));
    sub.reconcile_adapter_revision();

    // B and C are orphans — unreachable from root A.
    // A has no children now, so it's a leaf.
    assert_eq!(sub.projection().len(), 1);
    assert_eq!(sub.projection()[0], pn(1, 0));

    // Expanded must not contain orphans.
    assert!(!sub.is_expanded(n(1))); // A has no children → pruned.
    assert!(!sub.is_expanded(n(2))); // Unreachable → pruned.
}

// =============================================================================
// 12. Root replacement
// =============================================================================

#[test]
fn root_replacement() {
    //  A
    //  ├ B
    //  └ C
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(1));
    adapter.add_child(n(1), n(2));
    adapter.add_child(n(1), n(3));

    let mut sub = TreeSubstrate::new(adapter);
    sub.apply_expansion(TreeExpansionOp::Expand(n(1)));
    // Projection: A(0), B(1), C(2)
    assert_eq!(sub.projection().len(), 3);

    // Replace root A with new root D→E.
    {
        let adapter = sub.adapter_mut();
        adapter.roots.clear();
        adapter.roots.push(n(10));
        adapter.children_map.clear();
        adapter.children_map.insert(n(10), vec![n(11)]);
        adapter.rev += 1;
    }
    sub.reconcile_adapter_revision();

    // Projection is now just D (collapsed).
    assert_eq!(sub.projection().len(), 1);
    assert_eq!(sub.projection()[0], pn(10, 0));

    // Old expanded entries are gone.
    assert!(!sub.is_expanded(n(1)));

    // Expand D → E visible.
    sub.apply_expansion(TreeExpansionOp::Expand(n(10)));
    assert_eq!(sub.projection().len(), 2);
    assert_eq!(sub.projection()[1], pn(11, 1));
}

// =============================================================================
// 13. Deep tree safety
// =============================================================================

#[test]
fn deep_tree_safety() {
    // Build a chain of depth 1000: n(0) → n(1) → ... → n(999)
    let mut adapter = TestAdapter::new();
    adapter.add_root(n(0));
    for i in 0..999u64 {
        adapter.add_child(n(i), n(i + 1));
    }

    let mut sub = TreeSubstrate::new(adapter);

    // Expand all nodes.
    sub.apply_expansion(TreeExpansionOp::ExpandAll(n(0)));

    // All 1000 nodes visible.
    assert_eq!(sub.projection().len(), 1000);

    // Deepest node at depth 999.
    assert_eq!(sub.projection()[999], pn(999, 999));

    // No panic — iterative traversal handles deep trees.
}
