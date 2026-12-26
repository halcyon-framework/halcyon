//! Compile-only exact source proof for the single HAL385 §14 checkpoint.
use super::*;
use crate::renderer::{
    compiled_draw_plan::SurfaceCompiledData,
    frosted_glass::{
        Occurrence,
        prefix::{PrefixWitness, WitnessBuilder},
    },
    render_target::TargetDescriptor,
};

// Borrow the vertex, index and uniform data used by the compiled prefix.
pub(super) struct PrefixGeometry<'a> {
    pub rects:            &'a [RectVertex],
    pub rect_indices:     &'a [u16],
    pub images:           &'a [ImageVertex],
    pub image_indices:    &'a [u16],
    pub gradients:        &'a [GradientVertex],
    pub gradient_indices: &'a [u16],
    pub sdfs:             &'a [SdfRectVertex],
    pub sdf_indices:      &'a [u16],
    pub clips:            &'a [u8],
    pub gradient_params:  &'a [(u64, GradientParamsUniform)],
}

fn geometry<V: bytemuck::Pod>(proof: &mut WitnessBuilder, batch: &crate::renderer::batcher::DrawBatch, vertices: &[V], indices: &[u16]) -> Option<()> {
    let start = batch.vertex_range.start as usize;
    let end = start.checked_add(batch.vertex_range.count as usize)?;
    let vertices = vertices.get(start..end)?;
    let words: &[f32] = bytemuck::try_cast_slice(vertices).ok()?;
    proof.floats(words)?;

    let first = batch.index_range.start as usize;
    let indices = indices.get(first..first.checked_add(batch.index_range.count as usize)?)?;

    // Encode indices relative to the selected vertex slice. This keeps buffer
    // placement out of the geometry bytes while preserving index order.
    proof.u64(indices.len() as u64)?;
    for &index in indices {
        let normalized = (index as usize).checked_sub(start)?;
        if normalized >= vertices.len() {
            return None;
        }

        proof.u64(normalized as u64)?;
    }

    Some(())
}

impl WgpuRenderer {
    pub(super) fn optical_prefix_witness(
        &self,
        scene_key: u64,
        scene: &crate::renderer::draw_plan::SurfaceSceneData,
        surface: &SurfaceCompiledData,
        target: &TargetDescriptor,
        occurrences: &[Occurrence],
        data: &PrefixGeometry<'_>,
    ) -> Option<Arc<PrefixWitness>> {
        // The witness covers a Frosted prefix without Bloom.
        if occurrences.is_empty() || scene.bloom.is_some() {
            return None;
        }

        let commands = &surface.draw_commands;
        let cutoff = commands.iter().rposition(|c| matches!(c, SurfaceDrawCommand::FrostedGlass { .. }))? + 1;

        // The prefix must start at command zero and stay in the main underlay.
        if cutoff > surface.draw_ranges.main.end || surface.draw_ranges.main.start != 0 || commands[..cutoff].iter().any(|c| !c.in_main_underlay()) {
            return None;
        }

        let mut proof = WitnessBuilder::new();
        proof.u64(target.surface_id.raw())?;
        proof.u64(scene_key)?;
        proof.u64(cutoff as u64)?;
        proof.floats(&[target.logical_size.0, target.logical_size.1, target.scale_factor, self.rounded_clip_aa_radius])?;

        // Globals derive their logical dimensions from the physical extent and scale.
        let globals = Globals::new(
            target.physical_size.0 as f32 / target.scale_factor,
            target.physical_size.1 as f32 / target.scale_factor,
            target.physical_size.0 as f32,
            target.physical_size.1 as f32,
            self.gpu_rounded_clips_enabled,
        );
        proof.bytes(bytemuck::bytes_of(&globals))?;

        for color in [surface.clear_color.r, surface.clear_color.g, surface.clear_color.b, surface.clear_color.a] {
            if !color.is_finite() {
                return None;
            }
            proof.u64(color.to_bits())?;
        }

        // Follow the compiled draw-command order through the final Frosted marker.
        for command in &commands[..cutoff] {
            match command {
                SurfaceDrawCommand::FrostedGlass { ordinal, order, z_index } => {
                    proof.u64(1)?;
                    proof.u64(*ordinal)?;

                    // Match one source primitive at this ordinal, order and layer.
                    let mut sources = scene.primitives.iter().filter(|p| {
                        matches!(&p.data,
                        PrimitiveData::FrostedGlass { ordinal: candidate, .. } if candidate == ordinal)
                    });
                    let source = sources.next()?;
                    if sources.next().is_some() || source.key.effective_order() != *order || source.key.z_layer != *z_index {
                        return None;
                    }

                    proof.key(&source.key)?;

                    // Match one qualified occurrence for the packed shader inputs.
                    let mut records = occurrences.iter().filter(|p| p.ordinal == *ordinal);
                    let record = records.next()?;
                    if records.next().is_some() {
                        return None;
                    }

                    proof.bytes(bytemuck::bytes_of(&record.params))?;
                }
                SurfaceDrawCommand::Batch { batch_index, order, z_index } => {
                    proof.u64(2)?;

                    let batch = surface.frame_batches.batches.get(*batch_index)?;
                    if batch.key.effective_order() != *order || batch.key.z_layer != *z_index || batch.scene_key.get() != scene_key {
                        return None;
                    }

                    proof.key(&batch.key)?;
                    let clip = &batch.clip_state;
                    proof.floats(&[clip.rect.x, clip.rect.y, clip.rect.width, clip.rect.height])?;
                    if let Some(r) = clip.rounded {
                        proof.u64(1)?;
                        proof.floats(&[r.tl, r.tr, r.bl, r.br])?;
                    } else {
                        proof.u64(0)?;
                    }

                    match batch.key.pipeline {
                        PipelineId::Rect | PipelineId::Image => {
                            // The witness layout includes two copies of the uploaded clip row.
                            let offset = *surface.rounded_clip_offsets.get(&clip.hash)? as usize;
                            let actual_clip = data.clips.get(offset..offset.checked_add(std::mem::size_of::<RoundedClipUniform>())?)?;
                            let clip_words: &[f32] = bytemuck::try_cast_slice(actual_clip).ok()?;
                            proof.floats(clip_words)?;
                            let bytes = data.clips.get(offset..offset.checked_add(std::mem::size_of::<RoundedClipUniform>())?)?;
                            proof.floats(bytemuck::try_cast_slice(bytes).ok()?)?;

                            if batch.key.pipeline == PipelineId::Rect {
                                geometry(&mut proof, batch, data.rects, data.rect_indices)?;
                            } else {
                                let id = batch.key.texture_id?;
                                let image = self.image_textures.get(&id)?;

                                // Owned private CPU uploads supply this image evidence.
                                // Check the batch generation when one is present.
                                if !image.private_cpu_upload || image._texture.is_none() || batch.key.image_generation.is_some_and(|g| g != image.generation) {
                                    return None;
                                }

                                proof.image(id, image.generation)?;
                                proof.u64(match image.sampling {
                                    ImageSampling::Linear => 0,
                                    ImageSampling::Nearest => 1,
                                })?;
                                geometry(&mut proof, batch, data.images, data.image_indices)?;
                            }
                        }
                        PipelineId::SdfRect => geometry(&mut proof, batch, data.sdfs, data.sdf_indices)?,
                        PipelineId::Gradient => {
                            // Use the texture key, or zero when absent, to find the uploaded gradient row.
                            let hash = batch.key.texture_id.unwrap_or(0);
                            let uniform = &data.gradient_params.iter().find(|(key, _)| *key == hash)?.1;
                            let words: &[f32] = bytemuck::try_cast_slice(std::slice::from_ref(uniform)).ok()?;

                            if !words.iter().all(|v| v.is_finite()) {
                                return None;
                            }

                            proof.bytes(bytemuck::bytes_of(uniform))?;
                            geometry(&mut proof, batch, data.gradients, data.gradient_indices)?;
                        }
                        _ => return None,
                    }
                }
                SurfaceDrawCommand::Text { .. } | SurfaceDrawCommand::Path { .. } => return None,
            }
        }

        Some(Arc::new(proof.finish(cutoff, target.physical_size, self.surface_format)))
    }
}
