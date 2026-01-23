// =============================================================================
// RFC-HAL-172: Tree Projection over TabularView
// =============================================================================
//
// Tree behavior is a ROW-LEVEL PROJECTION layered on top of TabularView.
// It produces an index mapping (visible_indices) consumed by realization,
// following the same pattern as RFC-HAL-171 sort (index indirection, zero mutation).
//
// INVARIANT-TREE-1 (Projection): Tree behavior is a row-level projection only.
// INVARIANT-TREE-2 (No mutation): No tree logic may mutate column model,
//                                 geometry, header, or horizontal resolution.
// INVARIANT-TREE-3 (Indentation): Indentation does not modify column geometry.
// INVARIANT-TREE-4 (Realization): Expansion/collapse affects realization indices
//                                 only, never RowId identity or physical order.
// INVARIANT-TREE-5 (Stability): RowModel is never reordered, copied, or
//                                resized by tree operations.
// =============================================================================

/// Per-row tree metadata.
///
/// RFC-HAL-172: Tree metadata is external state, not owned by TabularView.
/// Each row may optionally carry this metadata for tree projection.
#[derive(Debug, Clone, Copy)]
pub struct TreeNodeMeta {
    /// Parent row index in RowModel (None for root nodes).
    pub parent_index: Option<usize>,
    /// Tree depth (0 for root nodes).
    pub depth: u32,
    /// Whether this node is expanded (children visible).
    pub expanded: bool,
    /// Whether this node has children.
    pub has_children: bool,
}

impl TreeNodeMeta {
    /// Create metadata for a root node.
    pub fn root(has_children: bool) -> Self {
        Self {
            parent_index: None,
            depth: 0,
            expanded: true,
            has_children,
        }
    }

    /// Create metadata for a child node.
    pub fn child(parent_index: usize, depth: u32, has_children: bool) -> Self {
        Self {
            parent_index: Some(parent_index),
            depth,
            expanded: true,
            has_children,
        }
    }

    /// Create a leaf node (no children).
    pub fn leaf(parent_index: usize, depth: u32) -> Self {
        Self {
            parent_index: Some(parent_index),
            depth,
            expanded: false,
            has_children: false,
        }
    }
}

/// Tree projection state.
///
/// RFC-HAL-172: Produces an index mapping of visible rows based on
/// tree expansion state. Follows the same pattern as SortState:
/// state → index mapping → realization.
///
/// INVARIANT-TREE-4: Expansion/collapse affects only which indices
/// appear in visible_indices, never RowModel content or order.
#[derive(Debug)]
pub struct TreeProjection {
    /// Per-row tree metadata (parallel to RowModel, indexed by RowModel index).
    nodes: Vec<TreeNodeMeta>,
    /// Cached visible row indices (subset of 0..nodes.len()).
    visible_indices: Vec<usize>,
    /// Version counter for change detection.
    version: u64,
    /// Whether visible indices need recomputation.
    dirty: bool,
}

impl TreeProjection {
    /// Create an empty (inactive) tree projection.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            visible_indices: Vec::new(),
            version: 0,
            dirty: false,
        }
    }

    /// Check if tree projection is active (has metadata).
    pub fn is_active(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Check if visible indices need recomputation.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Get the version counter.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Get cached visible row indices.
    ///
    /// Returns the subset of RowModel indices that are currently visible
    /// based on tree expansion state.
    pub fn visible_indices(&self) -> &[usize] {
        &self.visible_indices
    }

    /// Get tree metadata for a row.
    pub fn node_meta(&self, row_index: usize) -> Option<&TreeNodeMeta> {
        self.nodes.get(row_index)
    }

    /// Get tree depth for a row (0 if not in tree).
    pub fn depth(&self, row_index: usize) -> u32 {
        self.nodes.get(row_index).map_or(0, |n| n.depth)
    }

    /// Check if a row is expanded.
    pub fn is_expanded(&self, row_index: usize) -> bool {
        self.nodes.get(row_index).map_or(false, |n| n.expanded)
    }

    /// Check if a row has children.
    pub fn has_children(&self, row_index: usize) -> bool {
        self.nodes.get(row_index).map_or(false, |n| n.has_children)
    }

    /// Set tree metadata for all rows.
    ///
    /// RFC-HAL-172: Tree metadata is external state. This replaces
    /// the entire tree structure. Length must match RowModel.
    ///
    /// INVARIANT-TREE-5: This does NOT mutate RowModel.
    pub fn set_metadata(&mut self, nodes: Vec<TreeNodeMeta>) {
        self.nodes = nodes;
        self.version += 1;
        self.dirty = true;
    }

    /// Clear all tree metadata (deactivates tree projection).
    pub fn clear(&mut self) {
        if !self.nodes.is_empty() {
            self.nodes.clear();
            self.visible_indices.clear();
            self.version += 1;
            self.dirty = true;
        }
    }

    /// Expand a node (make its children visible).
    ///
    /// INVARIANT-TREE-4: Only affects visible_indices, not RowModel.
    pub fn expand(&mut self, row_index: usize) {
        if let Some(node) = self.nodes.get_mut(row_index) {
            if node.has_children && !node.expanded {
                node.expanded = true;
                self.version += 1;
                self.dirty = true;
            }
        }
    }

    /// Collapse a node (hide its children).
    ///
    /// INVARIANT-TREE-4: Only affects visible_indices, not RowModel.
    pub fn collapse(&mut self, row_index: usize) {
        if let Some(node) = self.nodes.get_mut(row_index) {
            if node.has_children && node.expanded {
                node.expanded = false;
                self.version += 1;
                self.dirty = true;
            }
        }
    }

    /// Toggle a node's expansion state.
    ///
    /// INVARIANT-TREE-4: Only affects visible_indices, not RowModel.
    pub fn toggle(&mut self, row_index: usize) {
        if let Some(node) = self.nodes.get_mut(row_index) {
            if node.has_children {
                node.expanded = !node.expanded;
                self.version += 1;
                self.dirty = true;
            }
        }
    }

    /// Clear the dirty flag after recomputation.
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    /// Compute visible row indices from current expansion state.
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Only determines which rows appear
    /// in the realization set. Never mutates RowModel.
    ///
    /// A row is visible if:
    /// - It is a root node (parent_index is None), OR
    /// - All of its ancestors are expanded.
    pub fn compute_visible_indices(&mut self) {
        self.visible_indices.clear();

        if self.nodes.is_empty() {
            return;
        }

        for (index, node) in self.nodes.iter().enumerate() {
            if self.is_row_visible(index, node) {
                self.visible_indices.push(index);
            }
        }

        self.dirty = false;
    }

    /// Check if a row is visible given current expansion state.
    ///
    /// A row is visible if all ancestors up to root are expanded.
    fn is_row_visible(&self, _index: usize, node: &TreeNodeMeta) -> bool {
        // Root nodes are always visible
        let mut current_parent = node.parent_index;

        while let Some(parent_idx) = current_parent {
            if let Some(parent) = self.nodes.get(parent_idx) {
                if !parent.expanded {
                    return false;
                }
                current_parent = parent.parent_index;
            } else {
                // Parent index out of bounds — treat as visible (broken tree)
                break;
            }
        }

        true
    }
}

impl Default for TreeProjection {
    fn default() -> Self {
        Self::new()
    }
}
