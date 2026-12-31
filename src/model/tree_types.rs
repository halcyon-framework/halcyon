//! Identity, topology-supply and expansion-request types for the standalone tree model.
//!
//! HAL251, HAL252 and HAL254 describe this family. Adapters retain topology,
//! stable-ID, ordering and revision obligations; [`TreeNodeId`] and raw
//! construction do not enforce those obligations. Expansion and visible
//! projection remain substrate-owned, separate from UI state.

use std::sync::atomic::{AtomicU64, Ordering};

/// Opaque node identifier with a private raw value.
///
/// Adapters must preserve stable unique identities. Raw construction and counter allocation do not establish topology, freshness or unlimited nonreuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeNodeId(u64);

impl TreeNodeId {
    /// Allocates from a function-local Relaxed atomic counter starting at `1`.
    ///
    /// There is no exhaustion check or reservation of caller-supplied raw IDs; adapter identity obligations remain with the caller.
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        TreeNodeId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// Wraps any raw value without zero, collision or reservation checks.
    pub const fn from_raw(id: u64) -> Self {
        TreeNodeId(id)
    }

    /// Copies the wrapped raw value without topology or freshness validation.
    pub const fn raw(&self) -> u64 {
        self.0
    }
}

impl Default for TreeNodeId {
    /// Allocates through [`Self::new`]; this is not a fixed zero/sentinel default.
    fn default() -> Self {
        Self::new()
    }
}

/// One cached visible preorder row, without stored parent or sibling links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectedNode {
    /// Adapter-owned stable node identity for this row.
    pub node_id: TreeNodeId,

    /// Visible hierarchy depth; explicit adapter roots have depth zero.
    pub depth: u16,
}

/// Synchronous source of an acyclic forest, stable identities and ordered children.
///
/// Supply unique stable IDs, consistent child hints and stable display order.
/// Roots must be explicit, nodes must not have multiple parents, and unknown
/// nodes must have no children. Topology/order changes must advance a monotone
/// revision. Expansion, projection and UI state belong to other owners.
///
/// The trait does not validate these obligations. Invalid cycles can make
/// consumer traversals fail to terminate; duplicate identities or excessive
/// depth can fail consumer checks. Returned slices are borrowed synchronously.
pub trait TreeAdapter {
    /// Borrows explicit root IDs in stable display order, without a synthetic visible root.
    fn roots(&self) -> &[TreeNodeId];

    /// Borrows children in stable display order.
    ///
    /// Return an empty slice for leaves and unknown IDs; the supplied forest must remain acyclic and identities unique.
    fn children(&self, node: TreeNodeId) -> &[TreeNodeId];

    /// Reports whether the node has children; the default returns `!self.children(node).is_empty()`.
    ///
    /// Overrides must remain consistent with supplied topology.
    fn has_children(&self, node: TreeNodeId) -> bool {
        !self.children(node).is_empty()
    }

    /// Returns the adapter's monotone topology/order revision.
    ///
    /// Advance it when roots, child membership or ordering changes. Consumers compare raw equality and do not enforce monotonicity or observe mutations automatically.
    fn revision(&self) -> u64;
}

/// Explicit expansion requests interpreted by the substrate, without action dispatch or UI effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeExpansionOp {
    /// Marks the target expanded only when the adapter reports children.
    Expand(TreeNodeId),

    /// Removes only the target's membership, retaining descendant expansion.
    Collapse(TreeNodeId),

    /// Removes an expanded target or adds it when expandable.
    Toggle(TreeNodeId),

    /// Marks expandable nodes reached through the target subtree.
    ExpandAll(TreeNodeId),

    /// Removes expansion from the target and all traversed descendants.
    CollapseAll(TreeNodeId),
}
