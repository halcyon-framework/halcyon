//! Logical single-focus navigation over an owned tree substrate.
//!
//! The adapter supplies topology and stable identities; [`Tree`] owns one
//! logical focus value and delegates expansion/projection to [`TreeSubstrate`].
//! This model does not own Widget/native focus, selection, geometry or routing.
//! Adapter mutation requires explicit revision reconciliation.

use super::{
    tree_substrate::TreeSubstrate,
    tree_types::{ProjectedNode, TreeAdapter, TreeExpansionOp, TreeNodeId},
};

/// Owns a standalone substrate and one logical focused node, without a selection model.
///
/// Focus moves use cached projection order; expansion and reconciliation rebuild
/// or consult the substrate and revalidate focus. Pure focus navigation does not
/// advance substrate revision. Adapter changes require explicit revision
/// reconciliation; borrowing this model grants no Widget/native focus authority.
///
/// Supply a valid acyclic adapter forest. Hidden-focus recovery scans current
/// adapter subtrees without a cycle cutoff rather than using stored parent links.
pub struct Tree<A: TreeAdapter> {
    substrate: TreeSubstrate<A>,
    focused:   Option<TreeNodeId>,
}

impl<A: TreeAdapter> Tree<A> {
    /// Builds an initially collapsed substrate and focuses its first projected root, or `None` when empty.
    pub fn new(adapter: A) -> Self {
        let substrate = TreeSubstrate::new(adapter);
        let focused = substrate.projection().first().map(|p| p.node_id);
        Self { substrate, focused }
    }

    // Cached projection and logical focus queries.

    /// Borrows the cached visible preorder projection; it does not refresh adapter changes.
    pub fn projection(&self) -> &[ProjectedNode] {
        self.substrate.projection()
    }

    /// Returns the substrate rebuild revision, initially `1`; pure focus moves do not advance it.
    pub fn revision(&self) -> u64 {
        self.substrate.revision()
    }

    /// Copies the logical focused node, without native or Widget focus effects.
    pub fn focused(&self) -> Option<TreeNodeId> {
        self.focused
    }

    /// Looks up the focused ID in the cached projection, returning `None` when no projected focus exists.
    pub fn focused_index(&self) -> Option<usize> {
        self.focused.and_then(|id| self.substrate.row_index(id))
    }

    // Logical navigation uses cached rows and current adapter hints.

    /// Moves logical focus to the previous visible row when one exists, without wrapping or rebuilding.
    pub fn move_up(&mut self) {
        if let Some(idx) = self.focused_index() {
            if idx > 0 {
                self.focused = Some(self.substrate.projection()[idx - 1].node_id);
            }
        }

        debug_assert!(self.verify_focus_invariant());
    }

    /// Moves logical focus to the next visible row when one exists, without wrapping or rebuilding.
    pub fn move_down(&mut self) {
        if let Some(idx) = self.focused_index() {
            let proj = self.substrate.projection();
            if idx + 1 < proj.len() {
                self.focused = Some(proj[idx + 1].node_id);
            }
        }

        debug_assert!(self.verify_focus_invariant());
    }

    /// For a focused node whose adapter reports children, expands it if collapsed or advances to the next visible row if already expanded.
    ///
    /// For a valid forest with consistent hints that row is the first child. Only the expansion path rebuilds the substrate.
    pub fn move_right(&mut self) {
        if let Some(id) = self.focused {
            if self.substrate.adapter().has_children(id) {
                if !self.substrate.is_expanded(id) {
                    // Expand before repairing logical focus.
                    self.substrate.apply_expansion(TreeExpansionOp::Expand(id));
                    self.revalidate_focus();
                } else {
                    // An expanded node advances to the next visible row.
                    if let Some(idx) = self.substrate.row_index(id) {
                        let proj = self.substrate.projection();
                        if idx + 1 < proj.len() {
                            self.focused = Some(proj[idx + 1].node_id);
                        }
                    }
                }
            }
        }

        debug_assert!(self.verify_focus_invariant());
    }

    /// Collapses an expanded focused node; otherwise finds its projected parent by scanning backward for depth minus one.
    ///
    /// Pure parent-focus movement does not rebuild the substrate.
    pub fn move_left(&mut self) {
        if let Some(id) = self.focused {
            if self.substrate.is_expanded(id) {
                // Collapse before repairing logical focus.
                self.substrate.apply_expansion(TreeExpansionOp::Collapse(id));
                self.revalidate_focus();
            } else {
                // Parent lookup uses cached preorder depth.
                if let Some(parent) = self.find_parent(id) {
                    self.focused = Some(parent);
                }
            }
        }

        debug_assert!(self.verify_focus_invariant());
    }

    /// Requests target expansion, rebuilds even for a logical no-op and revalidates focus.
    pub fn expand(&mut self, id: TreeNodeId) {
        self.substrate.apply_expansion(TreeExpansionOp::Expand(id));
        self.revalidate_focus();
    }

    /// Removes target expansion while preserving descendant memberships, then rebuilds and revalidates focus.
    pub fn collapse(&mut self, id: TreeNodeId) {
        self.substrate.apply_expansion(TreeExpansionOp::Collapse(id));
        self.revalidate_focus();
    }

    /// Toggles target membership using the current expandability hint, then rebuilds and revalidates focus.
    pub fn toggle(&mut self, id: TreeNodeId) {
        self.substrate.apply_expansion(TreeExpansionOp::Toggle(id));
        self.revalidate_focus();
    }

    /// Expands expandable nodes in the target subtree, rebuilds and revalidates focus.
    pub fn expand_all(&mut self, id: TreeNodeId) {
        self.substrate.apply_expansion(TreeExpansionOp::ExpandAll(id));
        self.revalidate_focus();
    }

    /// Removes target and descendant expansion, rebuilds and revalidates focus.
    pub fn collapse_all(&mut self, id: TreeNodeId) {
        self.substrate.apply_expansion(TreeExpansionOp::CollapseAll(id));
        self.revalidate_focus();
    }

    // Reconcile adapter changes before repairing logical focus.

    /// Reconciles an unequal adapter revision, then always revalidates logical focus.
    ///
    /// An equal raw adapter revision skips substrate rebuilding; monotonicity remains the adapter's obligation.
    pub fn reconcile(&mut self) {
        self.substrate.reconcile_adapter_revision();
        self.revalidate_focus();
    }

    // Adapter mutation is explicit; cached queries do not refresh it.

    /// Borrows the adapter without reconciling its topology or revision.
    pub fn adapter(&self) -> &A {
        self.substrate.adapter()
    }

    /// Mutably borrows the adapter without automatic refresh or invalidation.
    ///
    /// Advance its revision for topology/order changes and call [`Self::reconcile`] explicitly before relying on refreshed rows.
    pub fn adapter_mut(&mut self) -> &mut A {
        self.substrate.adapter_mut()
    }

    /// Looks up an ID in the cached row map, returning `None` when absent; this is not a current adapter-liveness check.
    pub fn row_index(&self, node: TreeNodeId) -> Option<usize> {
        self.substrate.row_index(node)
    }

    /// Reports stored expansion membership, including memberships hidden under collapsed ancestors.
    pub fn is_expanded(&self, id: TreeNodeId) -> bool {
        self.substrate.is_expanded(id)
    }

    // Logical focus repair and topology lookup.

    // Repair cached visibility using current adapter ancestry when focus becomes hidden.
    fn revalidate_focus(&mut self) {
        let proj = self.substrate.projection();

        // An empty projection has no logical focus.
        if proj.is_empty() {
            self.focused = None;
            return;
        }

        match self.focused {
            None => {
                // Nonempty rows need an initial logical focus.
                self.focused = Some(proj[0].node_id);
            }
            Some(id) => {
                // A still-visible focused ID is retained.
                if self.substrate.row_index(id).is_some() {
                    return;
                }

                // Prefer the deepest currently visible ancestor.
                if let Some(ancestor) = self.find_nearest_visible_ancestor(id) {
                    self.focused = Some(ancestor);
                    return;
                }

                // Otherwise fall back to the first visible row.
                self.focused = Some(proj[0].node_id);
            }
        }

        debug_assert!(self.verify_focus_invariant());
    }

    // Find the preceding depth level by scanning cached preorder, without parent pointers.
    fn find_parent(&self, node: TreeNodeId) -> Option<TreeNodeId> {
        let idx = self.substrate.row_index(node)?;
        let proj = self.substrate.projection();
        let current_depth = proj[idx].depth;

        if current_depth == 0 {
            return None; // Root node has no parent.
        }

        let target_depth = current_depth - 1;

        // Walk backward.
        for i in (0..idx).rev() {
            if proj[i].depth == target_depth {
                return Some(proj[i].node_id);
            }
        }

        None
    }

    // Find the deepest projected ancestor by scanning its current adapter subtree.
    fn find_nearest_visible_ancestor(&self, node: TreeNodeId) -> Option<TreeNodeId> {
        let proj = self.substrate.projection();

        // Equal depths keep the first candidate in projection order.
        let mut best: Option<(usize, TreeNodeId)> = None; // (depth, node_id)

        for p in proj {
            if self.is_ancestor_of(p.node_id, node) {
                match best {
                    None => best = Some((p.depth as usize, p.node_id)),
                    Some((d, _)) if (p.depth as usize) > d => best = Some((p.depth as usize, p.node_id)),
                    _ => {}
                }
            }
        }

        best.map(|(_, id)| id)
    }

    // Uncapped iterative DFS relies on the adapter's acyclic-forest obligation.
    fn is_ancestor_of(&self, ancestor: TreeNodeId, descendant: TreeNodeId) -> bool {
        let adapter = self.substrate.adapter();
        let mut stack = vec![ancestor];

        while let Some(node) = stack.pop() {
            for &child in adapter.children(node) {
                if child == descendant {
                    return true;
                }

                stack.push(child);
            }
        }

        false
    }

    // Debug validation checks only the cached projection/focus relationship.
    fn verify_focus_invariant(&self) -> bool {
        let proj = self.substrate.projection();

        if proj.is_empty() {
            return self.focused.is_none();
        }

        // A nonempty projection requires projected logical focus.
        match self.focused {
            None => false, // Forbidden: projection non-empty requires focus.
            Some(id) => self.substrate.row_index(id).is_some(),
        }
    }
}
