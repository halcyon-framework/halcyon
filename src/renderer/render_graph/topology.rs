//! CPU topology produced in the render graph Build phase (SPEC-HAL-084).
//!
//! Compilation takes this topology alongside caller-provided attachment views.

use super::{
    pass::{RenderPassNode, RenderPassNodeId},
    resources::ResourceDescriptor,
};

/// Registered passes and logical resource descriptors collected by the builder.
///
/// Pass records stay in registration order and are indexed by pass ID.
/// A separate list of IDs records execution order.
pub struct RenderGraphTopology {
    pub(crate) passes:       Vec<RenderPassNode>,
    pub(crate) sorted_order: Vec<RenderPassNodeId>,
    #[allow(dead_code, reason = "HAL-084 D.1 requires complete Build resource declarations")]
    pub(crate) resources:    Vec<ResourceDescriptor>,
}

impl RenderGraphTopology {
    /// Returns the number of registered pass records.
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Borrows the stored execution order as a slice of pass IDs.
    pub fn execution_order(&self) -> &[RenderPassNodeId] {
        &self.sorted_order
    }

    /// Borrows the pass record at the numeric index in `id`, or returns `None`
    /// when that index is out of range.
    pub fn get_pass(&self, id: RenderPassNodeId) -> Option<&RenderPassNode> {
        self.passes.get(id.0 as usize)
    }

    /// Returns a lazy iterator over borrowed passes in the stored execution
    /// order, skipping any ID without a corresponding pass record.
    pub fn passes_in_order(&self) -> impl Iterator<Item = &RenderPassNode> {
        self.sorted_order.iter().filter_map(|id| self.passes.get(id.0 as usize))
    }
}
