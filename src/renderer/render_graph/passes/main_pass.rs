//! SPEC-HAL-084: Main Pass Executor
//!
//! Renders all content to the swapchain:
//! 1. Non-text batches (rect primitives)
//! 2. Path draws
//! 3. Text with LCD-AA compositing (samples background texture)

use crate::core::math::RectF;
use crate::renderer::render_graph::executor::{PassContext, PassDrawScope};
use crate::renderer::render_graph::pass::{PassExecutionError, PassExecutor};
use crate::renderer::render_graph::passes::pipeline_dispatch::encode_batches_for_scope;
use crate::renderer::render_graph::resources::AttachmentHandle;

/// Executor for the main render pass.
///
/// Renders all content to the swapchain surface:
/// 1. Rect batches (non-text primitives)
/// 2. Path draws
/// 3. Text with LCD-AA compositing
///
/// # INV-RG-015 Compliance
///
/// This executor receives only:
/// - Encoder via PassContext
/// - Bound resources (textures, buffers)
/// - Draw data (batches, text quads)
/// - Renderer resources (pipelines, bind groups)
///
/// No access to Device, Queue, Surface, or resource pools.
pub struct MainPassExecutor {
    /// Handle to the swapchain texture view.
    pub output_attachment: AttachmentHandle,
}

impl MainPassExecutor {
    /// Create a new main pass executor.
    ///
    /// # Arguments
    /// * `output_attachment` - Handle to the swapchain output attachment.
    pub fn new(output_attachment: AttachmentHandle) -> Self {
        Self { output_attachment }
    }
}

impl PassExecutor for MainPassExecutor {
    fn execute(&self, ctx: &mut PassContext) -> Result<(), PassExecutionError> {
        let output_view = ctx
            .resources
            .get_attachment(self.output_attachment)
            .ok_or_else(|| {
                PassExecutionError::missing_attachment(ctx.pass_name, self.output_attachment)
            })?;

        let clear_color = ctx.constants.clear_color_wgpu();
        let constants = ctx.constants;
        let draw_data = ctx.draw_data;
        let render_resources = ctx.render_resources;
        let buffers = ctx.buffers;

        {
            let mut render_pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            encode_batches_for_scope(
                &mut render_pass,
                constants,
                draw_data,
                render_resources,
                buffers,
                PassDrawScope::MainUnderlay,
                true,
            );

            render_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            let target = draw_data.target;
            let path_start = draw_data.path_draw_offset;
            let path_end = path_start + draw_data.frame_batches.paths.len();
            render_resources.path_renderer.encode_draws_filtered(
                &mut render_pass,
                render_resources.path_globals_bind_group,
                render_resources.path_clips_bind_group,
                target.globals_offset,
                target.path_clips_offset,
                |path_idx| path_idx >= path_start && path_idx < path_end,
            );

            render_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            if let (Some(vb), Some(ib)) = (buffers.text_vertex_buffer, buffers.text_index_buffer) {
                let text_quads = draw_data.text_quads;
                if !text_quads.is_empty() {
                    render_pass.set_pipeline(&render_resources.text_pipeline.pipeline);
                    render_pass.set_vertex_buffer(0, vb.slice(..));
                    render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    render_pass.set_bind_group(
                        0,
                        render_resources.rect_globals_bind_group,
                        &[target.globals_offset],
                    );
                    render_pass.set_bind_group(1, render_resources.text_bind_group, &[]);

                    let mut current_clip: Option<Option<RectF>> = None;
                    let text_index_start = draw_data.text_quad_offset * 6;
                    let mut batch_start: u32 = text_index_start;
                    let mut batch_visible = true;

                    for (i, quad) in text_quads.iter().enumerate() {
                        let quad_clip = quad.clip_rect;
                        if current_clip.is_none() || current_clip != Some(quad_clip) {
                            if current_clip.is_some() {
                                let batch_end = text_index_start + (i * 6) as u32;
                                if batch_visible && batch_end > batch_start {
                                    render_pass.draw_indexed(batch_start..batch_end, 0, 0..1);
                                }
                            }

                            let (sx, sy, sw, sh) = match quad_clip {
                                None => (0, 0, constants.physical_width, constants.physical_height),
                                Some(clip) => constants.clip_rect_to_scissor(Some(&clip)),
                            };
                            batch_visible = sw > 0 && sh > 0;
                            if batch_visible {
                                render_pass.set_scissor_rect(sx, sy, sw, sh);
                            }
                            current_clip = Some(quad_clip);
                            batch_start = text_index_start + (i * 6) as u32;
                        }
                    }

                    let final_end = text_index_start + (text_quads.len() * 6) as u32;
                    if batch_visible && final_end > batch_start {
                        render_pass.draw_indexed(batch_start..final_end, 0, 0..1);
                    }
                }
            }
        }

        Ok(())
    }
}
