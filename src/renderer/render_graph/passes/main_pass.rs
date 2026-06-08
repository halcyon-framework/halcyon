//! SPEC-HAL-084: Main Pass Executor
//!
//! Renders all content to the swapchain:
//! 1. Non-text batches (rect primitives)
//! 2. Path draws
//! 3. Text with LCD-AA compositing (samples background texture)

use crate::core::math::RectF;
use crate::renderer::batcher::PipelineId;
use crate::renderer::render_graph::executor::{PassContext, PassDrawScope};
use crate::renderer::render_graph::pass::{PassExecutionError, PassExecutor};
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
        // Get the output texture view from bound resources
        let output_view = ctx
            .resources
            .get_attachment(self.output_attachment)
            .ok_or_else(|| {
                PassExecutionError::missing_attachment(ctx.pass_name, self.output_attachment)
            })?;

        // Convert clear color to wgpu format
        let clear_color = wgpu::Color {
            r: ctx.constants.clear_color.r as f64,
            g: ctx.constants.clear_color.g as f64,
            b: ctx.constants.clear_color.b as f64,
            a: ctx.constants.clear_color.a as f64,
        };

        // Begin the main render pass
        {
            let mut render_pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main Render Pass"),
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

            // ================================================================
            // Part 1: Render rect batches
            // ================================================================
            if let (Some(vb), Some(ib)) = (ctx.vertex_buffer, ctx.index_buffer) {
                render_pass.set_pipeline(ctx.render_resources.rect_pipeline);
                render_pass.set_vertex_buffer(0, vb.slice(..));
                render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                let scope = PassDrawScope::MainUnderlay;
                let target = ctx.draw_data.target;
                let mut rect_batch_idx = 0usize;

                for (batch_idx, batch) in ctx.draw_data.frame_batches.batches.iter().enumerate() {
                    // SPEC-R-002 Stage 3: Verify batch ordering invariant
                    #[cfg(debug_assertions)]
                    if batch_idx > 0 {
                        let prev_batch = &ctx.draw_data.frame_batches.batches[batch_idx - 1];
                        debug_assert!(
                            prev_batch.key <= batch.key,
                            "SPEC-R-002: Renderer batch order violated - batch[{}].key > batch[{}].key",
                            batch_idx - 1,
                            batch_idx
                        );
                    }

                    // Only render rect pipeline batches (text handled separately)
                    if batch.key.pipeline != PipelineId::Rect {
                        continue;
                    }

                    let rect_globals_idx = rect_batch_idx;
                    rect_batch_idx += 1;

                    if !target.batch_matches(ctx.draw_data.frame_batches, scope, batch_idx, batch) {
                        continue;
                    }

                    // Bind per-batch globals
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        rect_globals_idx < ctx.draw_data.per_batch_globals.len(),
                        "DEBUG: rect_globals_idx ({}) >= per_batch_globals.len() ({}) - bind group mismatch!",
                        rect_globals_idx,
                        ctx.draw_data.per_batch_globals.len()
                    );
                    if let Some((_buf, bg)) = ctx.draw_data.per_batch_globals.get(rect_globals_idx)
                    {
                        render_pass.set_bind_group(0, bg, &[]);
                    }

                    // SPEC-R-001 Stage 3: Debug assertion - ClipState/hash must match
                    #[cfg(debug_assertions)]
                    debug_assert_eq!(
                        batch.clip_state.hash, batch.key.clip_hash,
                        "SPEC-R-001: batch ClipState hash ({}) != key.clip_hash ({})",
                        batch.clip_state.hash, batch.key.clip_hash
                    );

                    // SPEC-R-020 Stage 14: Use dynamic offset to bind per-batch clip
                    let clip_offset = ctx
                        .draw_data
                        .rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0);

                    #[cfg(debug_assertions)]
                    {
                        debug_assert!(
                            ctx.draw_data
                                .rounded_clip_offsets
                                .get(&batch.clip_state.hash)
                                .is_some(),
                            "DEBUG: clip_state.hash ({}) not in rounded_clip_offsets! Batch {} pipeline {:?}",
                            batch.clip_state.hash,
                            batch_idx,
                            batch.key.pipeline
                        );
                    }

                    render_pass.set_bind_group(
                        1,
                        ctx.render_resources.rounded_clip_bind_group,
                        &[clip_offset],
                    );

                    // SPEC-R-001 Stage 3: Canonical scissor path for batched primitives
                    let clip_ref = if batch.clip_state.is_none() {
                        None
                    } else {
                        Some(&batch.clip_state.rect)
                    };
                    let (sx, sy, sw, sh) = ctx.constants.clip_rect_to_scissor(clip_ref);
                    render_pass.set_scissor_rect(sx, sy, sw, sh);

                    let start = batch.index_range.start;
                    let end = batch.index_range.end();
                    render_pass.draw_indexed(start..end, 0, 0..1);
                }
            }

            // ================================================================
            // Part 2: Render path draws
            // ================================================================
            render_pass.set_scissor_rect(
                0,
                0,
                ctx.constants.physical_width,
                ctx.constants.physical_height,
            );
            let target = ctx.draw_data.target;
            let paths = &ctx.draw_data.frame_batches.paths;
            ctx.render_resources.path_renderer.encode_draws_filtered(
                &mut render_pass,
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

            // ================================================================
            // Part 3: Render text with LCD-AA compositing
            // ================================================================
            if let (Some(vb), Some(ib)) = (ctx.text_vertex_buffer, ctx.text_index_buffer) {
                let text_quads = ctx.draw_data.text_quads;
                if !text_quads.is_empty() {
                    render_pass.set_pipeline(&ctx.render_resources.text_pipeline.pipeline);
                    render_pass.set_bind_group(0, ctx.render_resources.text_bind_group, &[]);
                    render_pass.set_vertex_buffer(0, vb.slice(..));
                    render_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);

                    #[cfg(debug_assertions)]
                    let text_total_indices = text_quads.len() as u32 * 6;

                    // SPEC-R-020: Group consecutive quads by clip_rect and render with scissor
                    let mut batch_start_quad: usize = 0;
                    let mut current_clip: Option<Option<RectF>> = None;

                    for (quad_idx, quad) in text_quads.iter().enumerate() {
                        let is_last = quad_idx == text_quads.len() - 1;
                        let clip_changed =
                            current_clip.is_some() && current_clip != Some(quad.clip_rect);

                        if clip_changed {
                            // Emit draw call for previous batch
                            let batch_end_quad = quad_idx;
                            let index_start = (batch_start_quad * 6) as u32;
                            let index_end = (batch_end_quad * 6) as u32;

                            #[cfg(debug_assertions)]
                            {
                                debug_assert!(
                                    index_start < index_end,
                                    "SPEC-R-020: text batch index_start ({}) must be < index_end ({})",
                                    index_start,
                                    index_end
                                );
                                debug_assert!(
                                    index_end <= text_total_indices,
                                    "SPEC-R-020: text batch index_end ({}) exceeds total ({})",
                                    index_end,
                                    text_total_indices
                                );
                            }

                            if index_start < index_end {
                                let prev_clip = current_clip.unwrap();
                                let (sx, sy, sw, sh) =
                                    ctx.constants.clip_rect_to_scissor(prev_clip.as_ref());
                                render_pass.set_scissor_rect(sx, sy, sw, sh);
                                render_pass.draw_indexed(index_start..index_end, 0, 0..1);
                            }

                            batch_start_quad = quad_idx;
                        }

                        current_clip = Some(quad.clip_rect);

                        // On last quad, emit final batch
                        if is_last {
                            let index_start = (batch_start_quad * 6) as u32;
                            let index_end = ((quad_idx + 1) * 6) as u32;

                            #[cfg(debug_assertions)]
                            {
                                debug_assert!(
                                    index_start < index_end,
                                    "SPEC-R-020: final text batch index_start ({}) must be < index_end ({})",
                                    index_start,
                                    index_end
                                );
                                debug_assert!(
                                    index_end <= text_total_indices,
                                    "SPEC-R-020: final text batch index_end ({}) exceeds total ({})",
                                    index_end,
                                    text_total_indices
                                );
                            }

                            if index_start < index_end {
                                let (sx, sy, sw, sh) =
                                    ctx.constants.clip_rect_to_scissor(quad.clip_rect.as_ref());
                                render_pass.set_scissor_rect(sx, sy, sw, sh);
                                render_pass.draw_indexed(index_start..index_end, 0, 0..1);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }
}
