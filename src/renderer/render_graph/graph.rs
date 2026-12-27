//! Compile and Execute entry points for the render graph (SPEC-HAL-084).
//!
//! The facade takes a topology from the Build phase and encodes its passes
//! with prepared resources supplied by the caller.

use super::{
    executor::{BoundResources, CompiledGraph, FrameConstants, FrameDrawData, PassContext, PipelineBuffers, RenderResources},
    pass::PassExecutionError,
    resources::AttachmentHandle,
    topology::RenderGraphTopology,
};
use std::collections::HashMap;

/// Stateless facade for preparing a graph's execution bundle and encoding
/// its passes.
///
/// The separate Build phase belongs to [`RenderGraphBuilder`](super::builder::RenderGraphBuilder).
pub struct RenderGraph;

impl RenderGraph {
    /// Packages the borrowed topology, per-frame constants and caller-supplied
    /// attachment views as a [`CompiledGraph`].
    ///
    /// Moves the attachment map into the bound resources as supplied. The
    /// buffer map starts empty and the frosted resource slot starts at `None`.
    pub fn compile<'a>(
        topology: &'a RenderGraphTopology,
        constants: FrameConstants,
        attachments: HashMap<AttachmentHandle, wgpu::TextureView>,
    ) -> CompiledGraph<'a> {
        // SPEC-HAL-084 INV-RG-003 binds the supplied attachments to built topology before Execute.
        let bound_resources = BoundResources {
            frosted: None,
            attachments,
            buffers: HashMap::new(),
        };

        CompiledGraph {
            topology,
            bound_resources,
            constants,
        }
    }

    /// Encodes passes sequentially in the recorded execution order.
    ///
    /// Each pass gets a fresh context with its name, the caller's encoder,
    /// the compiled resources and constants, and the supplied prepared draw
    /// data, render resources and pipeline buffers.
    ///
    /// Success returns `Ok(())` after encoding. The caller keeps the encoder
    /// for later finishing. Submission and presentation are separate steps.
    ///
    /// # Errors
    ///
    /// Returns the first [`PassExecutionError`] and skips later passes.
    /// Commands already recorded remain in the encoder.
    #[allow(clippy::too_many_arguments)]
    pub fn execute<'a>(
        compiled: &'a CompiledGraph,
        encoder: &'a mut wgpu::CommandEncoder,
        draw_data: FrameDrawData<'a>,
        render_resources: RenderResources<'a>,
        buffers: PipelineBuffers<'a>,
    ) -> Result<(), PassExecutionError> {
        // Reborrow the encoder for one pass at a time.
        for pass in compiled.topology.passes_in_order() {
            let mut ctx = PassContext {
                pass_name: pass.name,
                encoder,
                resources: &compiled.bound_resources,
                constants: compiled.constants,
                draw_data: FrameDrawData {
                    target:                          draw_data.target,
                    frame_batches:                   draw_data.frame_batches,
                    rounded_clip_offsets:            draw_data.rounded_clip_offsets,
                    shadow_params_offsets:           draw_data.shadow_params_offsets,
                    gradient_params_offsets:         draw_data.gradient_params_offsets,
                    analytic_surface_params_offsets: draw_data.analytic_surface_params_offsets,
                    color_picker_sv_params_offsets:  draw_data.color_picker_sv_params_offsets,
                    radial_gauge_params_offsets:     draw_data.radial_gauge_params_offsets,
                    text_quads:                      draw_data.text_quads,
                    text_quad_offset:                draw_data.text_quad_offset,
                    path_draw_offset:                draw_data.path_draw_offset,
                    draw_commands:                   draw_data.draw_commands,
                    draw_ranges:                     draw_data.draw_ranges,
                },
                render_resources: RenderResources {
                    rect_pipeline:                      render_resources.rect_pipeline,
                    rect_globals_bind_group:            render_resources.rect_globals_bind_group,
                    rounded_clip_bind_group:            render_resources.rounded_clip_bind_group,
                    shadow_pipeline:                    render_resources.shadow_pipeline,
                    shadow_params_bind_group:           render_resources.shadow_params_bind_group,
                    gradient_pipeline:                  render_resources.gradient_pipeline,
                    gradient_params_bind_group:         render_resources.gradient_params_bind_group,
                    analytic_surface_pipeline:          render_resources.analytic_surface_pipeline,
                    analytic_surface_params_bind_group: render_resources.analytic_surface_params_bind_group,
                    color_picker_sv_pipeline:           render_resources.color_picker_sv_pipeline,
                    color_picker_sv_params_bind_group:  render_resources.color_picker_sv_params_bind_group,
                    radial_gauge_pipeline:              render_resources.radial_gauge_pipeline,
                    radial_gauge_params_bind_group:     render_resources.radial_gauge_params_bind_group,
                    sdf_rect_pipeline:                  render_resources.sdf_rect_pipeline,
                    shape_pipeline:                     render_resources.shape_pipeline,
                    image_pipeline:                     render_resources.image_pipeline,
                    presence_terminal_pipelines:        render_resources.presence_terminal_pipelines,
                    image_bind_groups:                  render_resources.image_bind_groups,
                    image_index_capacity:               render_resources.image_index_capacity,
                    path_globals_bind_group:            render_resources.path_globals_bind_group,
                    path_clips_bind_group:              render_resources.path_clips_bind_group,
                    path_renderer:                      render_resources.path_renderer,
                    text_pipeline:                      render_resources.text_pipeline,
                    text_bind_group:                    render_resources.text_bind_group,
                },
                buffers,
            };

            // SPEC-HAL-084 INV-COMPILE-003 gives pass execution prepared resources and an encoder, leaving uploads to Compile.
            // SPEC-HAL-084 INV-RG-013 leaves submission and presentation to the caller.
            pass.executor.execute(&mut ctx)?;
        }

        Ok(())
    }
}
