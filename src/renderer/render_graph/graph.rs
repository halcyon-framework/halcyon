//! SPEC-HAL-084: RenderGraph Core
//!
//! The RenderGraph struct that orchestrates Build/Compile/Execute phases.
//! This is the main entry point for the render graph system.

use super::executor::{
    BoundResources, CompiledGraph, FrameConstants, FrameDrawData, PassContext, RenderResources,
};
use super::pass::PassExecutionError;
use super::resources::AttachmentHandle;
use super::topology::RenderGraphTopology;
use std::collections::HashMap;

/// The RenderGraph orchestrates GPU pass execution.
///
/// # Phase Separation (INV-RG-003)
///
/// 1. **Build**: RenderGraphBuilder produces RenderGraphTopology
/// 2. **Compile**: RenderGraph::compile() binds physical resources
/// 3. **Execute**: RenderGraph::execute() runs pass executors
///
/// # Invariants
///
/// - INV-RG-001: Orchestration only — no geometry generation
/// - INV-RG-002: DrawPlan is sole input; SceneCache never reaches RenderGraph
/// - INV-RG-013: No submission/presentation — returns after encoding
/// - INV-RG-015: Pass executors have constrained access
pub struct RenderGraph;

impl RenderGraph {
    /// Compile phase: bind physical resources to logical handles.
    ///
    /// # Arguments
    ///
    /// * `topology` - The Build phase output.
    /// * `constants` - Per-frame constants (viewport, scale, etc.).
    /// * `attachments` - Physical texture views bound to attachment handles.
    ///
    /// # Returns
    ///
    /// CompiledGraph ready for Execute phase.
    pub fn compile(
        topology: RenderGraphTopology,
        constants: FrameConstants,
        attachments: HashMap<AttachmentHandle, wgpu::TextureView>,
    ) -> CompiledGraph {
        let bound_resources = BoundResources {
            attachments,
            buffers: HashMap::new(),
        };

        CompiledGraph {
            topology,
            bound_resources,
            constants,
        }
    }

    /// Execute phase: run all pass executors in topological order.
    ///
    /// # Arguments
    ///
    /// * `compiled` - The Compile phase output.
    /// * `encoder` - The command encoder to record GPU commands into.
    /// * `draw_data` - Per-frame draw data from Batcher.
    /// * `render_resources` - Renderer-owned resources (pipelines, bind groups).
    /// * `vertex_buffer` - Optional rect vertex buffer.
    /// * `index_buffer` - Optional rect index buffer.
    /// * `text_vertex_buffer` - Optional text vertex buffer.
    /// * `text_index_buffer` - Optional text index buffer.
    ///
    /// # INV-RG-013 Compliance
    ///
    /// This method does NOT call queue.submit() or surface.present().
    /// Those operations belong to the platform layer.
    #[allow(clippy::too_many_arguments)]
    pub fn execute<'a>(
        compiled: &'a CompiledGraph,
        encoder: &'a mut wgpu::CommandEncoder,
        draw_data: FrameDrawData<'a>,
        render_resources: RenderResources<'a>,
        vertex_buffer: Option<&'a wgpu::Buffer>,
        index_buffer: Option<&'a wgpu::Buffer>,
        text_vertex_buffer: Option<&'a wgpu::Buffer>,
        text_index_buffer: Option<&'a wgpu::Buffer>,
    ) -> Result<(), PassExecutionError> {
        // Create PassContext for executors
        // Note: We need to handle the mutable borrow of encoder carefully
        // by executing passes sequentially.

        for pass in compiled.topology.passes_in_order() {
            // Create a fresh PassContext for each pass
            // This is a bit awkward because we need &mut encoder
            let mut ctx = PassContext {
                pass_name: pass.name,
                encoder,
                resources: &compiled.bound_resources,
                constants: compiled.constants,
                draw_data: FrameDrawData {
                    target: draw_data.target,
                    frame_batches: draw_data.frame_batches,
                    per_batch_globals: draw_data.per_batch_globals,
                    rounded_clip_offsets: draw_data.rounded_clip_offsets,
                    text_quads: draw_data.text_quads,
                },
                render_resources: RenderResources {
                    rect_pipeline: render_resources.rect_pipeline,
                    rounded_clip_bind_group: render_resources.rounded_clip_bind_group,
                    path_globals_bind_group: render_resources.path_globals_bind_group,
                    path_clips_bind_group: render_resources.path_clips_bind_group,
                    path_renderer: render_resources.path_renderer,
                    text_pipeline: render_resources.text_pipeline,
                    text_bind_group: render_resources.text_bind_group,
                },
                vertex_buffer,
                index_buffer,
                text_vertex_buffer,
                text_index_buffer,
            };

            pass.executor.execute(&mut ctx)?;
        }

        Ok(())
    }
}
