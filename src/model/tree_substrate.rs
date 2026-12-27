//! Explicit expansion state and cached preorder projection over an owned adapter.
//!
//! HAL251 and HAL254 describe this family. [`TreeSubstrate`] rebuilds visible
//! rows and their index, then prunes expansion against full adapter reachability.
//! Topology, identity and ordering remain adapter obligations; callers explicitly
//! reconcile revision changes. This model performs no UI or rendering work.

use std::collections::{HashMap, HashSet};

use super::tree_types::{ProjectedNode, TreeAdapter, TreeExpansionOp, TreeNodeId};

/// Owns an adapter, explicit expansion membership, cached preorder rows and a row index.
///
/// Each rebuild projects explicit roots at depth zero, descends only through
/// expanded nodes and separately scans all reachable adapter topology to prune
/// unreachable memberships, including collapsed branches. Initial construction
/// finishes at revision `1`; every expansion request rebuilds even for a logical
/// no-op. Revisions use ordinary integer increments, not an observer or clock.
///
/// The adapter must supply a valid acyclic forest with stable unique IDs and
/// consistent hints. Visible traversal has no cycle cutoff; expanded depth beyond
/// `u16` panics, and debug checks verify row uniqueness/index consistency. This
/// is not a universal cycle, depth or panic-safety guarantee.
pub struct TreeSubstrate<A: TreeAdapter> {
    adapter: A,

    // Membership can survive under collapsed ancestors.
    expanded: HashSet<TreeNodeId>,

    // Cached preorder and row map are rebuilt together.
    projection: Vec<ProjectedNode>,
    row_index:  HashMap<TreeNodeId, usize>,

    // Rebuild count and last explicitly reconciled adapter revision.
    revision:         u64,
    adapter_revision: u64,
}

impl<A: TreeAdapter> TreeSubstrate<A> {
    /// Takes ownership of the adapter, remembers its revision and performs the initial rebuild.
    ///
    /// Expansion starts empty; the cached projection contains the supplied roots at depth zero and substrate revision becomes `1`.
    pub fn new(adapter: A) -> Self {
        let adapter_rev = adapter.revision();
        let mut s = Self {
            adapter,
            expanded: HashSet::new(),
            projection: Vec::new(),
            row_index: HashMap::new(),
            revision: 0,
            adapter_revision: adapter_rev,
        };

        s.rebuild();

        s
    }

    /// Borrows cached visible preorder rows, without automatic adapter reconciliation.
    pub fn projection(&self) -> &[ProjectedNode] {
        &self.projection
    }

    /// Looks up an ID in the cached row map, returning `None` when absent.
    pub fn row_index(&self, node: TreeNodeId) -> Option<usize> {
        self.row_index.get(&node).copied()
    }

    /// Reports stored set membership, which can remain hidden under a collapsed ancestor.
    ///
    /// Reachable entries that became non-expandable are removed by explicit changed-revision reconciliation.
    pub fn is_expanded(&self, node: TreeNodeId) -> bool {
        self.expanded.contains(&node)
    }

    /// Test-only: clone of expanded set for direct invariant verification.
    #[cfg(test)]
    pub(crate) fn expanded_clone(&self) -> HashSet<TreeNodeId> {
        self.expanded.clone()
    }

    /// Applies the requested membership operation and always performs a full rebuild.
    ///
    /// Collapse removes only the target, preserving descendant memberships; CollapseAll
    /// removes the traversed subtree. Even leaf, unknown or otherwise ineffective
    /// requests advance rebuild revision. Reachability pruning alone does not remove
    /// reachable entries that became non-expandable.
    ///
    /// # Panics
    ///
    /// Panics if expanded traversal exceeds `u16` depth or debug row/index checks fail.
    /// Invalid cyclic adapter input can fail to terminate; no topology validation or
    /// transactional panic isolation is added.
    pub fn apply_expansion(&mut self, op: TreeExpansionOp) {
        match op {
            TreeExpansionOp::Expand(id) => {
                // INV-TREE-STATE-001: insertion requires the current expandable hint.
                if self.adapter.has_children(id) {
                    self.expanded.insert(id);
                }
            }
            TreeExpansionOp::Collapse(id) => {
                // Retain descendant expansion for later re-expansion of this target.
                self.expanded.remove(&id);
            }
            TreeExpansionOp::Toggle(id) => {
                if self.expanded.contains(&id) {
                    self.expanded.remove(&id);
                } else if self.adapter.has_children(id) {
                    self.expanded.insert(id);
                }
            }
            TreeExpansionOp::ExpandAll(id) => self.expand_all(id),
            TreeExpansionOp::CollapseAll(id) => self.collapse_all(id),
        }

        // Every request rebuilds, even when membership did not change.
        self.rebuild();
    }

    /// Reconciles any unequal raw adapter revision and rebuilds.
    ///
    /// Equal revision returns immediately. Otherwise remembers the new value, scans
    /// full reachability and retains only reachable, currently expandable entries
    /// before rebuilding. Monotonicity is required from the adapter but not checked;
    /// this performs no automatic observation or panic isolation.
    pub fn reconcile_adapter_revision(&mut self) {
        let current_rev = self.adapter.revision();

        // SPEC-HAL-252 INV-ADP-005 (draft) makes revision changes the adapter's signal for topology refresh.
        if current_rev == self.adapter_revision {
            return;
        }

        self.adapter_revision = current_rev;

        // Full reachability visits children independently of stored expansion.
        let adapter = &self.adapter;
        let mut reachable = HashSet::new();
        let mut stack: Vec<TreeNodeId> = adapter.roots().to_vec();
        while let Some(node) = stack.pop() {
            if reachable.insert(node) {
                for &child in adapter.children(node) {
                    stack.push(child);
                }
            }
        }

        // INV-TREE-STATE-001: reconcile reachability and current expandability.
        self.expanded.retain(|&id| reachable.contains(&id) && adapter.has_children(id));

        self.rebuild();
    }

    /// Copies the rebuild counter, incremented even for expansion no-ops; it is not an adapter revision or freshness credential.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Borrows the owned adapter without triggering reconciliation.
    pub fn adapter(&self) -> &A {
        &self.adapter
    }

    /// Mutably borrows the adapter without refreshing projection, expansion or row cache.
    ///
    /// Topology/order changes must advance adapter revision and be followed by explicit [`Self::reconcile_adapter_revision`].
    pub fn adapter_mut(&mut self) -> &mut A {
        &mut self.adapter
    }

    // Cached rows, full-topology pruning and local validation.

    // Rebuild visible preorder, then scan full topology for membership pruning.
    // Heap traversal does not validate cycles or remove the u16 depth limit.
    fn rebuild(&mut self) {
        self.projection.clear();
        self.row_index.clear();

        // Reverse-push explicit roots to preserve adapter order at depth zero.
        let roots: Vec<TreeNodeId> = self.adapter.roots().to_vec();
        let mut stack: Vec<(TreeNodeId, u16)> = Vec::with_capacity(roots.len());
        for &root in roots.iter().rev() {
            stack.push((root, 0));
        }

        while let Some((node, depth)) = stack.pop() {
            let idx = self.projection.len();
            self.projection.push(ProjectedNode { node_id: node, depth });
            self.row_index.insert(node, idx);

            if self.expanded.contains(&node) {
                let children: &[TreeNodeId] = self.adapter.children(node);
                // Push in reverse so first child is processed first.
                for &child in children.iter().rev() {
                    let next_depth = depth.checked_add(1).expect("Tree depth overflow (u16)");
                    stack.push((child, next_depth));
                }
            }
        }

        // Prune expansion against all reachable topology, not just visible rows.
        // This pass has a visited set; visible traversal above does not.
        let mut reachable = HashSet::with_capacity(self.projection.len());
        let mut reach_stack: Vec<TreeNodeId> = self.adapter.roots().to_vec();
        while let Some(node) = reach_stack.pop() {
            if reachable.insert(node) {
                for &child in self.adapter.children(node) {
                    reach_stack.push(child);
                }
            }
        }

        self.expanded.retain(|id| reachable.contains(id));

        self.revision += 1;

        debug_assert!(self.verify_invariants());
    }

    // Expand along current child hints; valid acyclic adapter topology is required.
    fn expand_all(&mut self, root: TreeNodeId) {
        // SPEC-HAL-253 INV-EXP-003 (draft) visits descendants for bulk expansion.
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            if self.adapter.has_children(node) {
                self.expanded.insert(node);
                for &child in self.adapter.children(node) {
                    stack.push(child);
                }
            }
        }
    }

    // Remove descendant memberships using topology, independently of child hints.
    fn collapse_all(&mut self, root: TreeNodeId) {
        // SPEC-HAL-253 INV-EXP-003 (draft) visits descendants for bulk collapse.
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            self.expanded.remove(&node);
            for &child in self.adapter.children(node) {
                stack.push(child);
            }
        }
    }

    // Debug-only checks over cached row uniqueness and index consistency.
    fn verify_invariants(&self) -> bool {
        // INV-TREE-STATE-002: No duplicate node IDs in projection.
        let mut seen = HashSet::with_capacity(self.projection.len());
        for p in &self.projection {
            if !seen.insert(p.node_id) {
                return false;
            }
        }

        // SPEC-HAL-254 §7: projection[row_index[node]].node_id == node
        for (&node, &idx) in &self.row_index {
            if idx >= self.projection.len() || self.projection[idx].node_id != node {
                return false;
            }
        }

        // row_index must cover all projected nodes.
        if self.row_index.len() != self.projection.len() {
            return false;
        }

        true
    }
}
