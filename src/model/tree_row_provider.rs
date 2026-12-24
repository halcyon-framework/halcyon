//! Passive row access to standalone tree projections.
//!
//! [`TreeRowProvider`] exposes row order, identity, depth and expansion facts.
//! [`TreeListProjection`] borrows a [`Tree`] without copying rows or reconciling
//! adapter changes. These interfaces perform no layout, virtualization, input
//! routing or Widget mounting.

use super::{
    tree::Tree,
    tree_types::{TreeAdapter, TreeNodeId},
};

/// Passive row-access contract for a cached tree projection.
///
/// This interface supplies identity, depth and expansion facts; it performs no reconciliation, geometry, selection or virtualization.
pub trait TreeRowProvider {
    /// Returns the number of rows in the current cached projection.
    fn row_count(&self) -> usize;

    /// Copies the ID at a valid projection row.
    ///
    /// # Panics
    ///
    /// Panics if `row >= self.row_count()`.
    fn node_id_at(&self, row: usize) -> TreeNodeId;

    /// Looks up a cached row for the supplied ID, returning `None` when not projected.
    fn row_index_of(&self, node: TreeNodeId) -> Option<usize>;

    /// Returns row depth, with explicit roots at zero.
    ///
    /// # Panics
    ///
    /// Panics if `row >= self.row_count()`.
    fn depth_at(&self, row: usize) -> u16;

    /// Reports the adapter's child hint for the ID at a valid row.
    ///
    /// # Panics
    ///
    /// Panics if `row >= self.row_count()`.
    fn is_expandable(&self, row: usize) -> bool;

    /// Reports stored expansion membership for the ID at a valid row.
    ///
    /// # Panics
    ///
    /// Panics if `row >= self.row_count()`.
    fn is_expanded(&self, row: usize) -> bool;
}

/// Passive [`TreeRowProvider`] view borrowing a [`Tree`].
///
/// Construction stores only the tree reference, with no row copy or allocation.
/// Queries combine the cached projection with current adapter hints and stored
/// expansion. The owner must explicitly reconcile adapter changes; this view
/// neither refreshes state nor mounts or drives a widget.
pub struct TreeListProjection<'a, A: TreeAdapter> {
    tree: &'a Tree<A>,
}

impl<'a, A: TreeAdapter> TreeListProjection<'a, A> {
    /// Stores the borrowed tree reference without copying rows, allocating or reconciling.
    pub fn new(tree: &'a Tree<A>) -> Self {
        Self { tree }
    }
}

impl<'a, A: TreeAdapter> TreeRowProvider for TreeListProjection<'a, A> {
    /// Returns the borrowed tree's cached projection length.
    fn row_count(&self) -> usize {
        self.tree.projection().len()
    }

    /// Copies the cached row's node ID.
    ///
    /// # Panics
    ///
    /// Panics when `row` is outside the cached projection.
    fn node_id_at(&self, row: usize) -> TreeNodeId {
        self.tree.projection()[row].node_id
    }

    /// Delegates to the borrowed tree's cached row map, returning `None` when absent.
    fn row_index_of(&self, node: TreeNodeId) -> Option<usize> {
        self.tree.row_index(node)
    }

    /// Copies the cached row's depth, with roots at zero.
    ///
    /// # Panics
    ///
    /// Panics when `row` is outside the cached projection.
    fn depth_at(&self, row: usize) -> u16 {
        self.tree.projection()[row].depth
    }

    /// Consults the current adapter hint for the cached row's ID, without reconciliation.
    ///
    /// # Panics
    ///
    /// Panics when `row` is outside the cached projection.
    fn is_expandable(&self, row: usize) -> bool {
        let node_id = self.tree.projection()[row].node_id;
        self.tree.adapter().has_children(node_id)
    }

    /// Reads stored expansion membership for the cached row's ID.
    ///
    /// # Panics
    ///
    /// Panics when `row` is outside the cached projection.
    fn is_expanded(&self, row: usize) -> bool {
        let node_id = self.tree.projection()[row].node_id;
        self.tree.is_expanded(node_id)
    }
}
