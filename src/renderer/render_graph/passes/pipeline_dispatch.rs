//! Shared target-scoped pipeline dispatch for RenderGraph passes.

use crate::renderer::batcher::PipelineId;
use crate::renderer::render_graph::executor::{
    FrameConstants, FrameDrawData, PassDrawScope, PipelineBuffers, RenderResources,
};

pub(super) fn encode_batches_for_scope<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    constants: FrameConstants,
    draw_data: FrameDrawData<'a>,
    render_resources: RenderResources<'a>,
    buffers: PipelineBuffers<'a>,
    scope: PassDrawScope,
    include_images: bool,
) {
    let target = draw_data.target;
    let mut current_pipeline: Option<PipelineId> = None;

    for (batch_idx, batch) in draw_data.frame_batches.batches.iter().enumerate() {
        if !target.batch_matches(draw_data.frame_batches, scope, batch_idx, batch) {
            continue;
        }
        if batch.key.pipeline == PipelineId::Text {
            continue;
        }
        if batch.key.pipeline == PipelineId::Image && !include_images {
            continue;
        }

        let clip_ref = if batch.clip_state.is_none() {
            None
        } else {
            Some(&batch.clip_state.rect)
        };
        let (sx, sy, sw, sh) = constants.clip_rect_to_scissor(clip_ref);
        if sw == 0 || sh == 0 {
            continue;
        }

        match batch.key.pipeline {
            PipelineId::Rect => {
                if let (Some(vb), Some(ib)) =
                    (buffers.rect_vertex_buffer, buffers.rect_index_buffer)
                {
                    if current_pipeline != Some(PipelineId::Rect) {
                        pass.set_pipeline(render_resources.rect_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::Rect);
                    }

                    let clip_offset = draw_data
                        .rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0);
                    pass.set_bind_group(
                        1,
                        render_resources.rounded_clip_bind_group,
                        &[clip_offset],
                    );
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::Shadow => {
                if let (Some(vb), Some(ib)) =
                    (buffers.shadow_vertex_buffer, buffers.shadow_index_buffer)
                {
                    if current_pipeline != Some(PipelineId::Shadow) {
                        pass.set_pipeline(render_resources.shadow_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::Shadow);
                    }

                    let params_hash = batch.key.texture_id.unwrap_or(0);
                    let params_offset = draw_data
                        .shadow_params_offsets
                        .get(&params_hash)
                        .copied()
                        .unwrap_or(0);
                    pass.set_bind_group(
                        1,
                        render_resources.shadow_params_bind_group,
                        &[params_offset],
                    );
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::Gradient => {
                if let (Some(vb), Some(ib)) = (
                    buffers.gradient_vertex_buffer,
                    buffers.gradient_index_buffer,
                ) {
                    if current_pipeline != Some(PipelineId::Gradient) {
                        pass.set_pipeline(render_resources.gradient_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::Gradient);
                    }

                    let params_hash = batch.key.texture_id.unwrap_or(0);
                    let params_offset = draw_data
                        .gradient_params_offsets
                        .get(&params_hash)
                        .copied()
                        .unwrap_or(0);
                    pass.set_bind_group(
                        1,
                        render_resources.gradient_params_bind_group,
                        &[params_offset],
                    );
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::ColorPickerSv => {
                if let (Some(vb), Some(ib)) = (
                    buffers.color_picker_sv_vertex_buffer,
                    buffers.color_picker_sv_index_buffer,
                ) {
                    if current_pipeline != Some(PipelineId::ColorPickerSv) {
                        pass.set_pipeline(render_resources.color_picker_sv_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::ColorPickerSv);
                    }

                    let hue_bits = batch.key.texture_id.unwrap_or(0);
                    let params_offset = draw_data
                        .color_picker_sv_params_offsets
                        .get(&hue_bits)
                        .copied()
                        .unwrap_or(0);
                    pass.set_bind_group(
                        1,
                        render_resources.color_picker_sv_params_bind_group,
                        &[params_offset],
                    );
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::SdfRect => {
                if let (Some(pipeline), Some(vb), Some(ib)) = (
                    render_resources.sdf_rect_pipeline,
                    buffers.sdf_rect_vertex_buffer,
                    buffers.sdf_rect_index_buffer,
                ) {
                    if current_pipeline != Some(PipelineId::SdfRect) {
                        pass.set_pipeline(pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::SdfRect);
                    }

                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::Shape => {
                if let (Some(pipeline), Some(vb), Some(ib)) = (
                    render_resources.shape_pipeline,
                    buffers.shape_vertex_buffer,
                    buffers.shape_index_buffer,
                ) {
                    if current_pipeline != Some(PipelineId::Shape) {
                        pass.set_pipeline(pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::Shape);
                    }

                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::RadialGauge => {
                if let (Some(vb), Some(ib)) = (
                    buffers.radial_gauge_vertex_buffer,
                    buffers.radial_gauge_index_buffer,
                ) {
                    if current_pipeline != Some(PipelineId::RadialGauge) {
                        pass.set_pipeline(render_resources.radial_gauge_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::RadialGauge);
                    }

                    let param_hash = batch.key.texture_id.unwrap_or(0);
                    let params_offset = draw_data
                        .radial_gauge_params_offsets
                        .get(&param_hash)
                        .copied()
                        .unwrap_or(0);
                    pass.set_bind_group(
                        1,
                        render_resources.radial_gauge_params_bind_group,
                        &[params_offset],
                    );
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            PipelineId::Image => {
                if let (Some(vb), Some(ib)) =
                    (buffers.image_vertex_buffer, buffers.image_index_buffer)
                {
                    if current_pipeline != Some(PipelineId::Image) {
                        pass.set_pipeline(render_resources.image_pipeline);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                        pass.set_bind_group(
                            0,
                            render_resources.rect_globals_bind_group,
                            &[target.globals_offset],
                        );
                        current_pipeline = Some(PipelineId::Image);
                    }

                    #[cfg(debug_assertions)]
                    {
                        let end = batch.index_range.end();
                        debug_assert!(
                            end <= render_resources.image_index_capacity,
                            "INV-IMG-001: Image batch index range {}..{} exceeds compiled buffer capacity {}",
                            batch.index_range.start,
                            end,
                            render_resources.image_index_capacity
                        );
                    }

                    let Some(tex_id) = batch.key.texture_id else {
                        continue;
                    };
                    let image_bind_group = match render_resources.image_bind_groups.get(&tex_id) {
                        Some(bind_group) => *bind_group,
                        None => {
                            #[cfg(debug_assertions)]
                            panic!(
                                "INV-IMG-001: Execute phase found no entry for texture_id={} — INV-IMG-005 should have rejected this at compile",
                                tex_id
                            );
                            #[cfg(not(debug_assertions))]
                            continue;
                        }
                    };

                    let clip_offset = draw_data
                        .rounded_clip_offsets
                        .get(&batch.clip_state.hash)
                        .copied()
                        .unwrap_or(0);
                    #[cfg(debug_assertions)]
                    debug_assert!(
                        draw_data
                            .rounded_clip_offsets
                            .contains_key(&batch.clip_state.hash),
                        "INV-IMG-001: Image batch clip_state.hash={} not in rounded_clip_offsets",
                        batch.clip_state.hash
                    );
                    pass.set_bind_group(1, image_bind_group, &[clip_offset]);
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.draw_indexed(batch.index_range.start..batch.index_range.end(), 0, 0..1);
                }
            }
            _ => {}
        }
    }
}
