//! Overlay-pass encoding for SPEC-HAL-084.
//!
//! The pass loads the existing output and encodes the continuation after
//! the main prefix in the compiled order from SPEC-HAL-359.

use crate::renderer::render_graph::{
    executor::{FrameConstants, FrameDrawData, PassContext, PassDrawScope, PipelineBuffers, RenderResources},
    pass::{PassExecutionError, PassExecutor},
    passes::pipeline_dispatch::encode_draw_commands_for_scope,
    resources::AttachmentHandle,
};

/// Executor for the band-aware continuation selected by [`PassDrawScope::Overlay`].
pub struct OverlayPassExecutor {
    /// Graph-local handle used to borrow the output view from bound resources.
    pub output_attachment: AttachmentHandle,
}

impl OverlayPassExecutor {
    /// Stores the output handle for lookup when the pass has commands to encode.
    pub fn new(output_attachment: AttachmentHandle) -> Self {
        Self { output_attachment }
    }
}

impl OverlayPassExecutor {
    pub(crate) fn encode_with<'a>(
        &self,
        ctx: &'a mut PassContext<'_>,
        draw: impl FnOnce(&mut wgpu::RenderPass<'a>, FrameConstants, FrameDrawData<'a>, RenderResources<'a>, PipelineBuffers<'a>),
    ) -> Result<(), PassExecutionError> {
        let output_view = ctx
            .resources
            .get_attachment(self.output_attachment)
            .ok_or_else(|| PassExecutionError::missing_attachment(ctx.pass_name, self.output_attachment))?;

        let constants = ctx.constants;
        let draw_data = ctx.draw_data;
        let render_resources = ctx.render_resources;
        let buffers = ctx.buffers;

        {
            let mut overlay_pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label:                    Some("Overlay Pass"),
                color_attachments:        &[Some(wgpu::RenderPassColorAttachment {
                    depth_slice:    None,
                    view:           output_view,
                    resolve_target: None,
                    ops:            wgpu::Operations {
                        load:  wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes:         None,
                multiview_mask:           None,
                occlusion_query_set:      None,
            });

            overlay_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            draw(&mut overlay_pass, constants, draw_data, render_resources, buffers);
        }

        Ok(())
    }
}

impl PassExecutor for OverlayPassExecutor {
    /// Returns `Ok(())` before attachment lookup when the continuation is empty.
    ///
    /// Otherwise loads the bound view, starts with a full-target scissor,
    /// then encodes the continuation and stores the output. The shared
    /// encoder applies command clipping. A missing binding is reported
    /// before opening the pass.
    fn execute(&self, ctx: &mut PassContext) -> Result<(), PassExecutionError> {
        if !ctx
            .draw_data
            .draw_commands
            .iter()
            .any(|command| PassDrawScope::Overlay.contains_command(command))
        {
            return Ok(());
        }

        self.encode_with(ctx, |pass, constants, data, resources, buffers| {
            encode_draw_commands_for_scope(pass, constants, data, resources, buffers, PassDrawScope::Overlay);
        })
    }
}
