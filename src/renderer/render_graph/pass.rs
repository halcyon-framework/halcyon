//! Logical pass declarations and command encoding for SPEC-HAL-084.
//!
//! The builder uses pass declarations to order the graph. Executors later
//! record commands with the resources supplied to their pass context.

use super::{
    executor::PassContext,
    resources::{AttachmentHandle, BufferHandle, ResourceRef},
};

/// Opaque graph-local pass identifier assigned during builder registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassNodeId(pub(crate) u32);

/// A render pass's dependency declarations and boxed executor.
///
/// The builder uses the stored reads, writes and explicit dependency IDs when
/// building the topology.
pub struct RenderPassNode {
    /// Graph-local pass ID, replaced by the builder at registration.
    pub id: RenderPassNodeId,

    /// Static pass name. The builder checks for duplicates when building the topology.
    pub name: &'static str,

    /// Resource read declarations in stored order.
    pub reads: Vec<ResourceRef>,

    /// Resource write declarations in stored order.
    pub writes: Vec<ResourceRef>,

    /// Pass IDs declared as predecessors in the dependency order.
    pub explicit_deps: Vec<RenderPassNodeId>,

    /// Boxed implementation that records commands for the pass.
    pub executor: Box<dyn PassExecutor>,
}

impl RenderPassNode {
    /// Stores the supplied name and executor with empty read, write and
    /// dependency lists. Sets the ID to the placeholder `0`.
    pub fn new(name: &'static str, executor: Box<dyn PassExecutor>) -> Self {
        Self {
            id: RenderPassNodeId(0), // Placeholder until registration.
            name,
            reads: Vec::new(),
            writes: Vec::new(),
            explicit_deps: Vec::new(),
            executor,
        }
    }

    /// Appends one resource read declaration and returns the node.
    pub fn read(mut self, resource: ResourceRef) -> Self {
        self.reads.push(resource);
        self
    }

    /// Appends one resource write declaration and returns the node.
    pub fn write(mut self, resource: ResourceRef) -> Self {
        self.writes.push(resource);
        self
    }

    /// Appends one explicit predecessor ID and returns the node.
    pub fn depends_on(mut self, pass: RenderPassNodeId) -> Self {
        self.explicit_deps.push(pass);
        self
    }
}

/// Missing resource binding reported by a pass during command encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassExecutionError {
    /// The pass requested an attachment that has no bound view.
    MissingAttachment {
        /// Name of the reporting pass.
        pass: &'static str,

        /// Handle of the missing attachment.
        attachment: AttachmentHandle,
    },

    /// The pass requested a buffer that has no bound buffer entry.
    MissingBuffer {
        /// Name of the reporting pass.
        pass: &'static str,

        /// Handle of the missing buffer.
        buffer: BufferHandle,
    },
}

impl PassExecutionError {
    /// Creates a missing-attachment error with the supplied pass name and handle.
    pub const fn missing_attachment(pass: &'static str, attachment: AttachmentHandle) -> Self {
        Self::MissingAttachment { pass, attachment }
    }

    /// Creates a missing-buffer error with the supplied pass name and handle.
    pub const fn missing_buffer(pass: &'static str, buffer: BufferHandle) -> Self {
        Self::MissingBuffer { pass, buffer }
    }
}

impl std::fmt::Display for PassExecutionError {
    /// Formats the recorded pass name and the missing resource's kind and handle.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PassExecutionError::MissingAttachment { pass, attachment } => {
                write!(f, "Pass '{pass}' references missing attachment {attachment:?}")
            }
            PassExecutionError::MissingBuffer { pass, buffer } => {
                write!(f, "Pass '{pass}' references missing buffer {buffer:?}")
            }
        }
    }
}

impl std::error::Error for PassExecutionError {}

macro_rules! declare_pass_executor {
    ($($bounds:tt)*) => {
        /// Records a pass's GPU commands through its constrained context (INV-RG-015).
        ///
        /// The device, queue, surface, resource pools, scene cache and graph
        /// structure remain outside the executor interface. Submission and
        /// presentation are handled separately.
        ///
        /// `Send + Sync` are supertraits except on `wasm32` with
        /// `target_os = "unknown"` and the `atomics` target feature.
        pub trait PassExecutor $($bounds)* {
            /// Encodes the pass through the mutable command encoder in `ctx`.
            ///
            /// The context supplies the pass name and borrowed views of bound
            /// resources, frame constants, prepared draw data, render resources
            /// and pipeline buffers. The result can report an unavailable binding.
            fn execute(&self, ctx: &mut PassContext) -> Result<(), PassExecutionError>;
        }
    };
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown", target_feature = "atomics"))]
declare_pass_executor!();
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown", target_feature = "atomics")))]
declare_pass_executor!(: Send + Sync);
