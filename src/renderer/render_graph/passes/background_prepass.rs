//! SPEC-HAL-084: Background Prepass Executor
//!
//! Renders all non-text batches to the background texture for LCD-AA compositing.
//! This is Phase 5 of SPEC-HAL-064.

use crate::renderer::batcher::PipelineId;
use crate::renderer::render_graph::executor::{PassContext, PassDrawScope};
use crate::renderer::render_graph::pass::{PassExecutionError, PassExecutor};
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

        // Convert clear color to wgpu format
        let clear_color = wgpu::Color {
            r: ctx.constants.clear_color.r as f64,
            g: ctx.constants.clear_color.g as f64,
            b: ctx.constants.clear_color.b as f64,
            a: ctx.constants.clear_color.a as f64,
        };

        // Begin the background prepass render pass
        {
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

            // Render ALL non-text pipelines to background texture
            // This includes: Rect, Path
            if let (Some(vb), Some(ib)) = (ctx.vertex_buffer, ctx.index_buffer) {
                bg_pass.set_pipeline(ctx.render_resources.rect_pipeline);
                bg_pass.set_vertex_buffer(0, vb.slice(..));
                bg_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                let scope = PassDrawScope::Background;
                let target = ctx.draw_data.target;
                let mut rect_batch_idx = 0usize;

                for (batch_idx, batch) in ctx.draw_data.frame_batches.batches.iter().enumerate() {
                    // Skip text batches - background prepass is for non-text only
                    if batch.key.pipeline == PipelineId::Text {
                        continue;
                    }

                    // Only render rect pipeline for now (paths have their own pipeline)
                    if batch.key.pipeline != PipelineId::Rect {
                        continue;
                    }

                    let rect_globals_idx = rect_batch_idx;
                    rect_batch_idx += 1;

                    if !target.batch_matches(ctx.draw_data.frame_batches, scope, batch_idx, batch) {
                        continue;
                    }

                    // Bind fresh buffer for each draw
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        rect_globals_idx < ctx.draw_data.per_batch_globals.len(),
                        "DEBUG [bg_pass]: rect_globals_idx ({}) >= per_batch_globals.len() ({}) - bind group mismatch!",
                        rect_globals_idx,
                        ctx.draw_data.per_batch_globals.len()
                    );
                    if let Some((_buf, bg)) = ctx.draw_data.per_batch_globals.get(rect_globals_idx)
                    {
                        bg_pass.set_bind_group(0, bg, &[]);
                    }

                    // SPEC-R-020 Stage 14: Use dynamic offset to bind per-batch clip
                    let clip_offset = ctx
                        .draw_data
                        .rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0); // Fallback to "no clip" entry at offset 0

                    #[cfg(debug_assertions)]
                    debug_assert!(
                        ctx.draw_data
                            .rounded_clip_offsets
                            .get(&batch.clip_state.hash)
                            .is_some(),
                        "DEBUG [bg_pass]: clip_state.hash ({}) not in rounded_clip_offsets!",
                        batch.clip_state.hash
                    );

                    bg_pass.set_bind_group(
                        1,
                        ctx.render_resources.rounded_clip_bind_group,
                        &[clip_offset],
                    );

                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = ctx.constants.clip_rect_to_scissor(clip_ref);
                    bg_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    bg_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // Render path draws to background texture
            bg_pass.set_scissor_rect(
                0,
                0,
                ctx.constants.physical_width,
                ctx.constants.physical_height,
            );
            let target = ctx.draw_data.target;
            let paths = &ctx.draw_data.frame_batches.paths;
            ctx.render_resources.path_renderer.encode_draws_filtered(
                &mut bg_pass,
                ctx.render_resources.path_globals_bind_group,
                ctx.render_resources.path_clips_bind_group,
                target.globals_offset,
                target.path_clips_offset,
                |path_idx| {
                    paths
                        .get(path_idx)
                        .is_some_and(|path| target.path_matches(path))
                },
            );
        }

        Ok(())
    }
}
