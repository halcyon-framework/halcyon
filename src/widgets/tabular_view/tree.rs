// =============================================================================
// RFC-HAL-172: Tree Projection over TabularSubstrate
// =============================================================================
//
// Tree behavior is a ROW-LEVEL PROJECTION layered on top of TabularSubstrate.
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
//
// INVARIANT-TREE-GUIDE-1 (Projection-only): Guide data is derived solely from
//                         TreeNodeMeta + structural ordering. No external state,
//                         no RowModel access, no side effects.
// INVARIANT-TREE-GUIDE-2 (Deterministic): For identical nodes[] + expanded flags,
//                         guide data is bit-identical.
// INVARIANT-TREE-GUIDE-3 (No geometry authority): Guide data does not alter any
//                         RectF / cell rect / column width/offset.
// INVARIANT-TREE-GUIDE-4 (Visibility-aware): Guide data is defined for all rows.
// INVARIANT-TREE-GUIDE-5 (Broken-parent handling): If parent_index is invalid,
//                         treat the node as root for guide purposes (no panic).
// INVARIANT-TREE-GUIDE-6 (No O(n²) per query): Computing guide data is amortized
//                         O(n) per recompute.
// =============================================================================

/// Per-row tree metadata.
///
/// RFC-HAL-172: Tree metadata is external state, not owned by TabularSubstrate.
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
    /// Per-row guide mask: bit `d` set means "draw vertical continuation line at depth d".
    ///
    /// INVARIANT-TREE-GUIDE-1: Derived solely from structural ordering + parent relationships.
    /// INVARIANT-TREE-GUIDE-6: Computed in O(n) per recompute.
    guide_masks: Vec<u64>,
    /// Per-row stem-down flag: true when node is expanded and has children.
    ///
    /// Indicates "draw vertical stem down from this node at its depth level".
    stem_down_flags: Vec<bool>,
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
            guide_masks: Vec::new(),
            stem_down_flags: Vec::new(),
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

    /// Get the guide mask for a row.
    ///
    /// INVARIANT-TREE-GUIDE-1: Derived solely from TreeNodeMeta + structural ordering.
    /// Bit `d` set means "draw vertical continuation line at depth d".
    /// Returns 0 for inactive/out-of-range indices.
    pub fn guide_mask(&self, row_index: usize) -> u64 {
        self.guide_masks.get(row_index).copied().unwrap_or(0)
    }

    /// Get the stem-down flag for a row.
    ///
    /// True means "draw vertical stem down from this node at its depth level"
    /// (the node is expanded and has children).
    /// Returns false for inactive/out-of-range indices.
    pub fn stem_down(&self, row_index: usize) -> bool {
        self.stem_down_flags
            .get(row_index)
            .copied()
            .unwrap_or(false)
    }

    /// Get the elbow depth for a row.
    ///
    /// The elbow/branch connector is drawn at the node's own depth level.
    /// Returns 0 for inactive/out-of-range indices.
    pub fn elbow_depth(&self, row_index: usize) -> u32 {
        self.nodes.get(row_index).map_or(0, |n| n.depth)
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
            self.guide_masks.clear();
            self.stem_down_flags.clear();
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

    /// Compute visible row indices and guide caches from current state.
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Only determines which rows appear
    /// in the realization set. Never mutates RowModel.
    ///
    /// Also computes guide_masks and stem_down_flags:
    /// - INVARIANT-TREE-GUIDE-1: Derived solely from TreeNodeMeta + structural ordering.
    /// - INVARIANT-TREE-GUIDE-6: O(n) total computation.
    ///
    /// A row is visible if:
    /// - It is a root node (parent_index is None), OR
    /// - All of its ancestors are expanded.
    pub fn compute_visible_indices(&mut self) {
        self.visible_indices.clear();

        if self.nodes.is_empty() {
            self.guide_masks.clear();
            self.stem_down_flags.clear();
            self.dirty = false;
            return;
        }

        // Compute visible indices
        for (index, node) in self.nodes.iter().enumerate() {
            if self.is_row_visible(index, node) {
                self.visible_indices.push(index);
            }
        }

        // Compute guide caches (O(n) amortized)
        self.compute_guide_caches();

        self.dirty = false;
    }

    /// Compute guide_masks and stem_down_flags for all nodes.
    ///
    /// INVARIANT-TREE-GUIDE-6: O(n) total — no per-query ancestor walks.
    ///
    /// Algorithm:
    /// 1. Reverse pass: determine last-child status for each node (based on
    ///    full nodes[] order, not visibility).
    /// 2. Forward pass: compute guide_masks top-down by inheriting parent mask
    ///    and setting bit(parent.depth) when parent is NOT last-child.
    /// 3. Linear pass: compute stem_down from expanded + has_children.
    fn compute_guide_caches(&mut self) {
        let n = self.nodes.len();

        // Phase 1: Determine last-child status per node.
        // A node is "last child" of its parent if no later node in nodes[]
        // shares the same parent_index.
        // INVARIANT-TREE-GUIDE-5: Invalid parent_index → treat as root group.
        let mut is_last_child = vec![false; n];
        let mut seen_child_of: Vec<bool> = vec![false; n];
        let mut seen_root_group = false;

        for i in (0..n).rev() {
            let effective_parent = match self.nodes[i].parent_index {
                Some(p) if p < n && p < i => Some(p),
                _ => None, // root or broken/backward parent → root group
            };
            match effective_parent {
                None => {
                    if !seen_root_group {
                        is_last_child[i] = true;
                        seen_root_group = true;
                    }
                }
                Some(p) => {
                    if !seen_child_of[p] {
                        is_last_child[i] = true;
                        seen_child_of[p] = true;
                    }
                }
            }
        }

        // Phase 2: Compute guide masks top-down.
        // guide_mask[child] = guide_mask[parent] | (if parent NOT last-child: 1 << parent.depth)
        self.guide_masks.clear();
        self.guide_masks.resize(n, 0);

        for i in 0..n {
            let effective_parent = match self.nodes[i].parent_index {
                Some(p) if p < n && p < i => Some(p),
                _ => None,
            };
            self.guide_masks[i] = match effective_parent {
                None => 0,
                Some(p) => {
                    let mut mask = self.guide_masks[p];
                    if !is_last_child[p] {
                        mask |= 1u64 << self.nodes[p].depth.min(63);
                    }
                    mask
                }
            };
        }

        // Phase 3: Compute stem_down flags.
        self.stem_down_flags.clear();
        self.stem_down_flags.resize(n, false);
        for i in 0..n {
            self.stem_down_flags[i] = self.nodes[i].has_children && self.nodes[i].expanded;
        }
    }

    /// Check if a row is visible given current expansion state.
    ///
    /// A row is visible if all ancestors up to root are expanded.
    /// INVARIANT-TREE-GUIDE-5: If parent_index is out of bounds or >= the
    /// current node's index (backward/self reference), treat as root (visible).
    fn is_row_visible(&self, index: usize, node: &TreeNodeMeta) -> bool {
        let mut current_parent = node.parent_index;
        let mut current_index = index;

        while let Some(parent_idx) = current_parent {
            if parent_idx >= self.nodes.len() || parent_idx >= current_index {
                // Out of bounds or backward/self reference — treat as root (visible)
                break;
            }
            let parent = &self.nodes[parent_idx];
            if !parent.expanded {
                return false;
            }
            current_index = parent_idx;
            current_parent = parent.parent_index;
        }

        true
    }
}

impl Default for TreeProjection {
    fn default() -> Self {
        Self::new()
    }
}
