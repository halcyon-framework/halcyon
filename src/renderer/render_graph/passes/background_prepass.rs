//! SPEC-HAL-084: Background Prepass Executor
//!
//! Renders all non-text batches to the background texture for LCD-AA compositing.
//! This is Phase 5 of SPEC-HAL-064.

use crate::renderer::render_graph::executor::{PassContext, PassDrawScope};
use crate::renderer::render_graph::pass::{PassExecutionError, PassExecutor};
use crate::renderer::render_graph::passes::pipeline_dispatch::encode_batches_for_scope;
use crate::renderer::render_graph::resources::AttachmentHandle;

/// Executor for the background prepass.
///
/// Renders all non-text batches (Rect, Path) to the text background texture.
/// This texture is then sampled by the text shader for LCD-AA compositing.
///
/// # INV-RG-015 Compliance
///
/// This executor receives only:
/// - Encoder via PassContext
/// - Bound resources (textures, buffers)
/// - Draw data (batches)
/// - Renderer resources (pipelines, bind groups)
///
/// No access to Device, Queue, Surface, or resource pools.
pub struct BackgroundPrepassExecutor {
    /// Handle to the background texture view (text_bg_view).
    pub bg_attachment: AttachmentHandle,
}

impl BackgroundPrepassExecutor {
    /// Create a new background prepass executor.
    ///
    /// # Arguments
    /// * `bg_attachment` - Handle to the background texture attachment.
    pub fn new(bg_attachment: AttachmentHandle) -> Self {
        Self { bg_attachment }
    }
}

impl PassExecutor for BackgroundPrepassExecutor {
    fn execute(&self, ctx: &mut PassContext) -> Result<(), PassExecutionError> {
        // Get the background texture view from bound resources
        let bg_view = ctx
            .resources
            .get_attachment(self.bg_attachment)
            .ok_or_else(|| {
                PassExecutionError::missing_attachment(ctx.pass_name, self.bg_attachment)
            })?;

        let clear_color = ctx.constants.clear_color_wgpu();

        #[cfg(debug_assertions)]
        {
            let bg_rect_batch_count = ctx
                .draw_data
                .frame_batches
                .batches
                .iter()
                .filter(|b| {
                    b.scene_key.get() == ctx.draw_data.target.scene_key
                        && b.key.pipeline == crate::renderer::batcher::PipelineId::Rect
                })
                .count();
            let bg_path_count = ctx
                .draw_data
                .frame_batches
                .paths
                .iter()
                .filter(|p| {
                    p.scene_key.get() == ctx.draw_data.target.scene_key
                        && !p.mesh.vertices.is_empty()
                        && !p.mesh.indices.is_empty()
                })
                .count();
            if !ctx.draw_data.text_quads.is_empty() && bg_rect_batch_count + bg_path_count == 0 {
                debug_assert!(
                    false,
                    "INV-BG-PREPASS: sampling bg_view ({} text_quads) but bg pass has 0 draws (scene_key={})",
                    ctx.draw_data.text_quads.len(),
                    ctx.draw_data.target.scene_key
                );
            }
        }

        let constants = ctx.constants;
        let draw_data = ctx.draw_data;
        let render_resources = ctx.render_resources;
        let buffers = ctx.buffers;

        // Begin the background prepass render pass
        {
            #[cfg(debug_assertions)]
            debug_assert!(
                constants.physical_width <= constants.background_width
                    && constants.physical_height <= constants.background_height,
                "INV-SCISSOR-ATTACHMENT (bg baseline): scissor ({}, {}) > attachment ({}, {})",
                constants.physical_width,
                constants.physical_height,
                constants.background_width,
                constants.background_height
            );
            let mut bg_pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Background Prepass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: bg_view,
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

            encode_batches_for_scope(
                &mut bg_pass,
                constants,
                draw_data,
                render_resources,
                buffers,
                PassDrawScope::Background,
                false,
            );

            // Render path draws to background texture
            bg_pass.set_scissor_rect(0, 0, constants.physical_width, constants.physical_height);
            let target = draw_data.target;
            let path_start = draw_data.path_draw_offset;
            let path_end = path_start
                + draw_data
                    .draw_commands
                    .iter()
                    .filter(|command| {
                        matches!(
                            command,
                            crate::renderer::compiled_draw_plan::SurfaceDrawCommand::Path { .. }
                        )
                    })
                    .count();
            render_resources.path_renderer.encode_draws_filtered(
                &mut bg_pass,
                render_resources.path_globals_bind_group,
                render_resources.path_clips_bind_group,
                target.globals_offset,
                target.path_clips_offset,
                |path_idx| path_idx >= path_start && path_idx < path_end,
            );
        }

        Ok(())
    }
}
