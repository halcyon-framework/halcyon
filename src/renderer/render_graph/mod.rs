//! Render graph orchestration with separate Build, Compile and Execute phases
//! (SPEC-HAL-084).
//!
//! | Phase | Current API | Output |
//! | --- | --- | --- |
//! | Build | `builder.build(&draw_plan)` | `Result<RenderGraphTopology, GraphError>` |
//! | Compile | `RenderGraph::compile(&topology, constants, attachments)` | `CompiledGraph<'_>` |
//! | Execute | `RenderGraph::execute(&compiled, &mut encoder, draw_data, render_resources, buffers)` | `Result<(), PassExecutionError>` |
//!
//! Build consumes the builder's registered passes and logical resources. Its
//! typed draw plan argument is currently unused. Compile takes the caller's
//! attachment views, and Execute records into the caller's encoder through
//! a constrained context per pass. Finishing the encoder, submitting commands
//! and presenting the result are separate steps.

pub mod builder;
pub mod executor;
mod forbidden;
pub mod graph;
mod guard;
pub mod pass;
pub mod passes;
pub mod resources;
pub mod topology;

pub use builder::{GraphError, RenderGraphBuilder};
pub use executor::{
    BoundResources, CompiledGraph, FrameConstants, FrameDrawData, PassContext, PassDrawScope, PipelineBuffers, RenderResources, TargetDrawContext,
};
pub use graph::RenderGraph;
pub use pass::{PassExecutionError, PassExecutor, RenderPassNode, RenderPassNodeId};
pub use passes::{MainPassExecutor, OverlayPassExecutor};
pub use resources::{AttachmentDesc, AttachmentHandle, AttachmentSize, BufferDesc, BufferHandle, ResourceDescriptor, ResourceRef};
pub use topology::RenderGraphTopology;
