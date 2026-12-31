//! Build-phase registration and dependency ordering for SPEC-HAL-084.
//!
//! The builder turns registered passes and logical resource descriptors into
//! a topology for later compilation.

use super::{
    pass::{RenderPassNode, RenderPassNodeId},
    resources::{AttachmentDesc, AttachmentHandle, BufferDesc, BufferHandle, ResourceDescriptor, ResourceRef},
    topology::RenderGraphTopology,
};
use std::collections::{HashMap, HashSet};

/// A validation or dependency-ordering failure while building a topology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    /// Dependency ordering stopped before all registered passes were sorted.
    CycleDetected {
        /// Names of passes with remaining incoming edges, including any
        /// downstream passes still blocked by the cycle.
        path: Vec<&'static str>,
    },

    /// A read or write references a resource index outside its kind's declared range.
    MissingResource {
        /// Name of the pass that declared the read or write.
        pass: &'static str,

        /// The out-of-bounds attachment or buffer reference.
        resource: ResourceRef,
    },

    /// An explicit dependency ID is outside the registered pass range.
    MissingDependency {
        /// Name of the pass that declared the dependency.
        pass: &'static str,

        /// The out-of-bounds dependency ID.
        dep: RenderPassNodeId,
    },

    /// More than one registered pass has the same name.
    DuplicatePassName {
        /// The repeated pass name.
        name: &'static str,
    },
}

impl std::fmt::Display for GraphError {
    /// Formats the recorded build error, joining the reported pass names with
    /// arrows for a cycle.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GraphError::CycleDetected { path } => {
                write!(f, "Dependency cycle detected: {}", path.join(" -> "))
            }
            GraphError::MissingResource { pass, resource } => {
                write!(f, "Pass '{}' references missing resource {:?}", pass, resource)
            }
            GraphError::MissingDependency { pass, dep } => {
                write!(f, "Pass '{}' depends on non-existent pass {:?}", pass, dep)
            }
            GraphError::DuplicatePassName { name } => {
                write!(f, "Duplicate pass name: '{}'", name)
            }
        }
    }
}

impl std::error::Error for GraphError {}

/// Collects pass registrations and logical resource descriptors for a render
/// graph topology.
///
/// # Usage
///
/// Build a topology for a main pass with a single declared output attachment.
///
/// ```no_run
/// use halcyon::compositor::Contract;
/// use halcyon::renderer::draw_plan::DrawPlan;
/// use halcyon::renderer::render_graph::{
///     AttachmentDesc, AttachmentSize, GraphError, MainPassExecutor,
///     RenderGraphBuilder, RenderGraphTopology, RenderPassNode, ResourceRef,
/// };
///
/// fn build_graph<P: Contract>(
///     draw_plan: &DrawPlan<P>,
///     format: wgpu::TextureFormat,
/// ) -> Result<RenderGraphTopology, GraphError> {
///     let mut builder = RenderGraphBuilder::new();
///     let output = builder.declare_attachment(AttachmentDesc {
///         label: "main-output",
///         size: AttachmentSize::SWAPCHAIN_FULL,
///         format,
///         samples: 1,
///         clear_color: Some(wgpu::Color::BLACK),
///         load_op: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
///         store_op: wgpu::StoreOp::Store,
///     });
///     let pass = RenderPassNode::new(
///         "main",
///         Box::new(MainPassExecutor { output_attachment: output }),
///     )
///     .write(ResourceRef::Attachment(output));
///     builder.add_pass(pass);
///
///     builder.build(draw_plan)
/// }
/// ```
pub struct RenderGraphBuilder {
    passes:             Vec<RenderPassNode>,
    resources:          Vec<ResourceDescriptor>,
    pass_names:         HashSet<&'static str>,
    next_pass_id:       u32,
    next_attachment_id: u32,
    next_buffer_id:     u32,
}

impl RenderGraphBuilder {
    /// Creates an empty builder with independent pass, attachment and buffer
    /// ID counters starting at zero.
    pub fn new() -> Self {
        Self {
            passes:             Vec::new(),
            resources:          Vec::new(),
            pass_names:         HashSet::new(),
            next_pass_id:       0,
            next_attachment_id: 0,
            next_buffer_id:     0,
        }
    }

    /// Stores the attachment descriptor and returns the next graph-local
    /// attachment handle.
    pub fn declare_attachment(&mut self, desc: AttachmentDesc) -> AttachmentHandle {
        let handle = AttachmentHandle(self.next_attachment_id);
        self.next_attachment_id += 1;
        self.resources.push(ResourceDescriptor::Attachment(desc));

        handle
    }

    /// Stores the buffer descriptor and returns the next graph-local buffer
    /// handle.
    pub fn declare_buffer(&mut self, desc: BufferDesc) -> BufferHandle {
        let handle = BufferHandle(self.next_buffer_id);
        self.next_buffer_id += 1;
        self.resources.push(ResourceDescriptor::Buffer(desc));

        handle
    }

    /// Registers a pass, replacing its ID with the next graph-local pass ID.
    ///
    /// The returned ID can be used for explicit dependencies. Duplicate
    /// names are checked when the graph is built.
    pub fn add_pass(&mut self, mut pass: RenderPassNode) -> RenderPassNodeId {
        let id = RenderPassNodeId(self.next_pass_id);
        self.next_pass_id += 1;
        pass.id = id;

        self.pass_names.insert(pass.name);
        self.passes.push(pass);

        id
    }

    /// Consumes the builder and returns the stored passes and logical
    /// resources with a dependency order for the pass IDs.
    ///
    /// The typed `_draw_plan` argument is currently unused. The order uses
    /// explicit dependencies and edges from the last registered writer of
    /// each resource to other passes that read it. Among ready passes, the
    /// greatest pass ID is chosen first. An empty builder yields an empty topology.
    ///
    /// # Errors
    ///
    /// Checks for duplicate pass names first, then checks resource indices in
    /// reads and writes against the declared count for their kind, then checks
    /// explicit dependency IDs against the registered pass count. The first
    /// failing check returns its corresponding [`GraphError`]. If dependencies
    /// prevent complete ordering, returns [`GraphError::CycleDetected`].
    pub fn build<P: crate::compositor::Contract>(self, _draw_plan: &super::super::draw_plan::DrawPlan<P>) -> Result<RenderGraphTopology, GraphError> {
        // Check the stored passes for duplicate names.
        let mut seen_names = HashSet::new();

        for pass in &self.passes {
            if !seen_names.insert(pass.name) {
                return Err(GraphError::DuplicatePassName { name: pass.name });
            }
        }

        // Bound each resource index by the number of declarations of its kind.
        let attachment_count = self.next_attachment_id;
        let buffer_count = self.next_buffer_id;

        for pass in &self.passes {
            for res in pass.reads.iter().chain(pass.writes.iter()) {
                match res {
                    ResourceRef::Attachment(h) if h.0 >= attachment_count => {
                        return Err(GraphError::MissingResource {
                            pass:     pass.name,
                            resource: res.clone(),
                        });
                    }
                    ResourceRef::Buffer(h) if h.0 >= buffer_count => {
                        return Err(GraphError::MissingResource {
                            pass:     pass.name,
                            resource: res.clone(),
                        });
                    }
                    _ => {}
                }
            }
        }

        // Check explicit dependencies against the registered pass count.
        let pass_count = self.passes.len() as u32;

        for pass in &self.passes {
            for dep in &pass.explicit_deps {
                if dep.0 >= pass_count {
                    return Err(GraphError::MissingDependency { pass: pass.name, dep: *dep });
                }
            }
        }

        // Order passes using resource edges and explicit dependencies.
        // SPEC-HAL-084 INV-RG-005 orders the passes from declared resource edges and dependencies.
        let sorted_order = self.topological_sort()?;

        // SPEC-HAL-084 INV-RG-007 stores resource descriptors in the built topology.
        // SPEC-HAL-084 INV-RG-002 keeps SceneCache out of this topology consumed by Compile and Execute.
        Ok(RenderGraphTopology {
            passes: self.passes,
            sorted_order,
            resources: self.resources,
        })
    }

    /// Perform topological sort with cycle detection.
    fn topological_sort(&self) -> Result<Vec<RenderPassNodeId>, GraphError> {
        // Build adjacency list from:
        // 1. Resource dependencies (write -> read)
        // 2. Explicit dependencies
        let mut adjacency: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut in_degree: HashMap<u32, usize> = HashMap::new();

        // Register every pass before deriving dependency edges.
        for pass in &self.passes {
            adjacency.entry(pass.id.0).or_default();
            in_degree.entry(pass.id.0).or_insert(0);
        }

        // Retain each resource's last registered writer for the existing dependency rule.
        let mut resource_writers: HashMap<ResourceRef, u32> = HashMap::new();

        for pass in &self.passes {
            for res in &pass.writes {
                resource_writers.insert(*res, pass.id.0);
            }
        }

        // Add edges: if pass A writes resource R and pass B reads R, then A -> B
        for pass in &self.passes {
            for res in &pass.reads {
                if let Some(&writer_id) = resource_writers.get(res) {
                    if writer_id != pass.id.0 {
                        adjacency.entry(writer_id).or_default().push(pass.id.0);
                        *in_degree.entry(pass.id.0).or_insert(0) += 1;
                    }
                }
            }
        }

        // Add explicit dependency edges
        for pass in &self.passes {
            for dep in &pass.explicit_deps {
                adjacency.entry(dep.0).or_default().push(pass.id.0);
                *in_degree.entry(pass.id.0).or_insert(0) += 1;
            }
        }

        // Seed Kahn's algorithm with the passes that have no remaining predecessors.
        let mut queue: Vec<u32> = in_degree.iter().filter(|(_, deg)| **deg == 0).map(|(id, _)| *id).collect();

        // Sorted pop order chooses the greatest ready pass ID deterministically.
        queue.sort();

        let mut result = Vec::new();
        let mut remaining = in_degree.clone();

        while let Some(node) = queue.pop() {
            result.push(RenderPassNodeId(node));

            if let Some(neighbors) = adjacency.get(&node) {
                for &neighbor in neighbors {
                    if let Some(deg) = remaining.get_mut(&neighbor) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push(neighbor);
                            queue.sort(); // Maintain deterministic order
                        }
                    }
                }
            }
        }

        // Refuse incomplete ordering instead of publishing a partial topology.
        if result.len() != self.passes.len() {
            // Report every still-blocked pass, including downstream passes.
            let in_cycle: Vec<&'static str> = self
                .passes
                .iter()
                .filter(|p| remaining.get(&p.id.0).copied().unwrap_or(0) > 0)
                .map(|p| p.name)
                .collect();

            return Err(GraphError::CycleDetected { path: in_cycle });
        }

        Ok(result)
    }
}

impl Default for RenderGraphBuilder {
    /// Creates an empty builder, equivalent to [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}
