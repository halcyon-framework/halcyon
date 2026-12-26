//! Main-pass encoding for SPEC-HAL-084.
//!
//! The pass clears its bound output attachment and encodes the unbanded main
//! prefix in the compiled order from SPEC-HAL-359.

use crate::renderer::render_graph::{
    executor::{FrameConstants, FrameDrawData, PassContext, PassDrawScope, PipelineBuffers, RenderResources},
    pass::{PassExecutionError, PassExecutor},
    passes::pipeline_dispatch::encode_draw_commands_for_scope,
    resources::AttachmentHandle,
};

/// Executor for the unbanded main prefix selected by [`PassDrawScope::MainUnderlay`].
pub struct MainPassExecutor {
    /// Graph-local handle used to borrow the output view from bound resources.
    pub output_attachment: AttachmentHandle,
}

impl MainPassExecutor {
    /// Stores the output handle for lookup when the pass executes.
    pub fn new(output_attachment: AttachmentHandle) -> Self {
        Self { output_attachment }
    }

    pub(crate) fn encode_with<'a>(
        &self,
        ctx: &'a mut PassContext<'_>,
        draw: impl FnOnce(&mut wgpu::RenderPass<'a>, FrameConstants, FrameDrawData<'a>, RenderResources<'a>, PipelineBuffers<'a>),
    ) -> Result<(), PassExecutionError> {
        let output_view = ctx
            .resources
            .get_attachment(self.output_attachment)
            .ok_or_else(|| PassExecutionError::missing_attachment(ctx.pass_name, self.output_attachment))?;

        let clear_color = ctx.constants.clear_color_wgpu();
        let constants = ctx.constants;
        let draw_data = ctx.draw_data;
        let render_resources = ctx.render_resources;
        let buffers = ctx.buffers;

        {
            let mut render_pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label:                    Some("Main Pass"),
                color_attachments:        &[Some(wgpu::RenderPassColorAttachment {
                    depth_slice:    None,
                    view:           output_view,
                    resolve_target: None,
                    ops:            wgpu::Operations {
                        load:  wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes:         None,
                multiview_mask:           None,
                occlusion_query_set:      None,
            });

            render_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            draw(&mut render_pass, constants, draw_data, render_resources, buffers);
        }

        Ok(())
    }
}

impl PassExecutor for MainPassExecutor {
    /// Clears the bound view to the frame's clear color, starts with a
    /// full-target scissor, then encodes the main prefix and stores the output.
    /// The shared encoder applies command clipping.
    ///
    /// Reports a missing attachment before opening the pass when the output
    /// handle has no bound view.
    fn execute(&self, ctx: &mut PassContext) -> Result<(), PassExecutionError> {
        self.encode_with(ctx, |pass, constants, draw_data, render_resources, buffers| {
            encode_draw_commands_for_scope(pass, constants, draw_data, render_resources, buffers, PassDrawScope::MainUnderlay);
        })
    }
}
