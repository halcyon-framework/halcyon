//! App-owned staged resources and authenticated Frame B CPU publication evidence.

use super::sdf_image_reservation::{SdfAuthenticatedAdmission, SdfTextureReservation};
use super::{SdfReservationError, WgpuRenderer};
use crate::core::math::{RectF, Size};
use crate::renderer::custom_render_pass::{
    CustomRenderPass, CustomRenderPassError, UnadmittedPreparationError,
};
use crate::renderer::image_binding::ImageBindingIdentity;
use crate::renderer::pixel_coverage::{
    PhysicalRect, PhysicalTargetMetrics, PixelCoverageError, physical_render_extent,
};
use crate::renderer::sdf_material_status::{
    SdfMaterialKey, SdfMaterialPublication, SdfMaterialStatus, SdfMaterialUnavailableCause,
};
use crate::renderer::sdf_static_material::{
    OUTSETS_1X, OUTSETS_2X, StaticSdfMaterial, StaticSdfPipelines,
};
use wgpu::util::DeviceExt;

#[derive(Clone)]
pub(crate) struct SdfMaterialFrameInput {
    pub(crate) key: SdfMaterialKey,
    pub(crate) request_revision: crate::renderer::sdf_material_status::SdfMaterialRevision,
    pub(crate) dark: bool,
    pub(crate) v2: bool,
    pub(crate) v3: bool,
    pub(crate) pressed: bool,
}

impl PartialEq for SdfMaterialFrameInput {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.dark == other.dark
            && self.v2 == other.v2
            && self.v3 == other.v3
            && (self.v3
                || (self.pressed == other.pressed
                    && self.request_revision == other.request_revision))
    }
}

/// Exact logical E and its source subrect; texture cell rounding never scales F.
struct MaterialMapping {
    coverage: RectF,
    uv: RectF,
    extent: PhysicalRect,
    material: StaticSdfMaterial,
    pressed_material: Option<StaticSdfMaterial>,
    cell_width: u32,
}

#[derive(Debug, thiserror::Error)]
enum PreparationError {
    #[error("only the admitted 1x and 2x static profiles are supported")]
    UnsupportedScale,
    #[error("invalid derived SDF coverage")]
    InvalidCoverage,
    #[error(transparent)]
    PixelCoverage(PixelCoverageError),
    #[error("invalid static material: {0}")]
    Material(&'static str),
    #[error(transparent)]
    Producer(CustomRenderPassError),
}

impl MaterialMapping {
    fn new(input: &SdfMaterialFrameInput) -> Result<Self, PreparationError> {
        let metrics = input.key.metrics();
        let scale = metrics.scale_factor;
        let [left, right, top, bottom] = match scale {
            1.0 => OUTSETS_1X,
            2.0 => OUTSETS_2X,
            _ => return Err(PreparationError::UnsupportedScale),
        };
        let face = metrics.final_logical_rect;
        let coverage = RectF::new(
            face.x - left,
            face.y - top,
            face.width + left + right,
            face.height + top + bottom,
        );
        if ![coverage.x, coverage.y, coverage.width, coverage.height]
            .iter()
            .all(|value| value.is_finite())
        {
            return Err(PreparationError::InvalidCoverage);
        }
        let target = PhysicalTargetMetrics::new(
            metrics.target_logical_extent,
            metrics.target_physical_extent,
            scale,
        )
        .map_err(PreparationError::PixelCoverage)?;
        let extent = physical_render_extent(Size::new(coverage.width, coverage.height), target)
            .map_err(PreparationError::PixelCoverage)?
            .ok_or(PreparationError::InvalidCoverage)?;
        // Enclose fractional E in whole source cells, then use matching UVs.
        // This padding is storage only, not a changed visual or layout outset.
        let contain = |extent: u32, logical: f32| {
            if (extent as f32) < logical * scale {
                extent.checked_add(1)
            } else {
                Some(extent)
            }
        };
        let contained_width =
            contain(extent.width, coverage.width).ok_or(PreparationError::InvalidCoverage)?;
        // Match the original cell's 2x2 derivative-quad alignment in both cells.
        // Extra source storage is excluded by UVs and does not enlarge E.
        let width = if input.v3 {
            contained_width
                .checked_add(contained_width & 1)
                .ok_or(PreparationError::InvalidCoverage)?
        } else {
            contained_width
        };
        let height =
            contain(extent.height, coverage.height).ok_or(PreparationError::InvalidCoverage)?;
        let texture_width = if input.v3 {
            width
                .checked_mul(2)
                .ok_or(PreparationError::InvalidCoverage)?
        } else {
            width
        };
        let uv = RectF::new(
            0.0,
            0.0,
            coverage.width * scale / texture_width as f32,
            coverage.height * scale / height as f32,
        );
        let half_size = [face.width * 0.5, face.height * 0.5];
        let center = [left + half_size[0], top + half_size[1]];
        let material = if input.v3 {
            StaticSdfMaterial::v3(input.dark, scale, half_size, center, false)
        } else if input.v2 {
            StaticSdfMaterial::v2(input.dark, scale, half_size, center, input.pressed)
        } else {
            StaticSdfMaterial::resting(input.dark, scale, half_size, center)
        }
        .map_err(PreparationError::Material)?;
        let pressed_material = if input.v3 {
            Some(
                StaticSdfMaterial::v3(
                    input.dark,
                    scale,
                    half_size,
                    [center[0] + width as f32 / scale, center[1]],
                    true,
                )
                .map_err(PreparationError::Material)?,
            )
        } else {
            None
        };
        Ok(Self {
            coverage,
            uv,
            extent: PhysicalRect::new(0, 0, texture_width, height),
            material,
            pressed_material,
            cell_width: width,
        })
    }
}

#[derive(Default)]
struct UnadmittedFront {
    reservation: Option<SdfTextureReservation>,
    producer: Option<CustomRenderPass>,
    prepared: bool,
}

impl Drop for UnadmittedFront {
    fn drop(&mut self) {
        if let Some(producer) = self.producer.take() {
            // Drop has no registrar or completion certificate. Keep the actual
            // front alive on shutdown/unwind instead of asserting safe disposal.
            std::mem::forget(producer);
            tracing::error!("Uncertified unadmitted SDF front retained at owner drop");
        }
    }
}

enum StagedFront {
    Unadmitted(UnadmittedFront),
    Admitted(SdfAuthenticatedAdmission),
}

#[derive(Debug, thiserror::Error)]
enum StagingFailure {
    #[error("preparation: {0}")]
    Preparation(PreparationError),
    #[error("reservation: {0:?}")]
    Reservation(SdfReservationError),
    #[error("preparation completion: {0:?}")]
    Completion(UnadmittedPreparationError),
    #[error("authenticated admission: {0:?}")]
    Admission(SdfReservationError),
}

impl StagingFailure {
    fn unavailable_cause(&self) -> Option<SdfMaterialUnavailableCause> {
        match self {
            Self::Preparation(PreparationError::Producer(_))
            | Self::Completion(
                UnadmittedPreparationError::Uncertified | UnadmittedPreparationError::PollFailed,
            )
            | Self::Admission(SdfReservationError::Front(_)) => {
                Some(SdfMaterialUnavailableCause::ProducerPreparationFailed)
            }
            Self::Admission(SdfReservationError::Admission(cause)) => Some(
                SdfMaterialUnavailableCause::BindingAdmissionFailed(cause.clone()),
            ),
            // Missing evidence, unsupported metrics and rejected owner keys are
            // not fabricated resource failures or a third material outcome.
            _ => None,
        }
    }
}

struct StagedMaterial {
    input: SdfMaterialFrameInput,
    mapping: Option<MaterialMapping>,
    front: StagedFront,
    failure: Option<StagingFailure>,
    retirement_pending: bool,
}

impl StagedMaterial {
    fn retire_if_ready(&mut self, renderer: &mut WgpuRenderer) -> bool {
        self.retirement_pending = false;
        match &mut self.front {
            StagedFront::Unadmitted(front) => {
                let Some(reservation) = front.reservation.as_ref() else {
                    return true;
                };
                match renderer.abort_unadmitted_sdf_reservation(
                    reservation,
                    &self.input.key,
                    &mut front.producer,
                ) {
                    Ok(retired) => {
                        self.retirement_pending = !retired;
                        retired
                    }
                    Err(error) => {
                        tracing::error!(?error, "SDF unadmitted abort retained its resources");
                        false
                    }
                }
            }
            StagedFront::Admitted(admission) => match admission.retire_if_ready(renderer) {
                Ok(retired) => {
                    self.retirement_pending = !retired;
                    retired
                }
                Err(error) => {
                    tracing::error!(?error, "SDF generation retirement remains uncertified");
                    false
                }
            },
        }
    }
}

/// Bounded by the qualified requests; unresolved obsolete resources block new
/// allocation rather than accumulating another generation on every frame.
#[derive(Default)]
pub(crate) struct SdfMaterialStaging {
    pipelines: Option<StaticSdfPipelines>,
    v2_pipelines: Option<StaticSdfPipelines>,
    v3_pipelines: Option<StaticSdfPipelines>,
    materials: Vec<StagedMaterial>,
}

impl SdfMaterialStaging {
    /// Continuation within one still-selected stateful profile, never a new K.
    pub(crate) fn can_continue_selection(
        &self,
        prospective: &SdfMaterialFrameInput,
        selected: &SdfMaterialKey,
    ) -> bool {
        self.materials.iter().any(|material| {
            &material.input.key == selected
                && (prospective.v2 || prospective.v3)
                && prospective.v2 == material.input.v2
                && prospective.v3 == material.input.v3
                && prospective.dark == material.input.dark
                && (!prospective.v3 || prospective.key == *selected)
                && prospective.key.same_owner_target(selected)
        })
    }

    pub(crate) fn continuing_publication(
        &self,
        renderer: &mut WgpuRenderer,
        prospective: &SdfMaterialFrameInput,
        selected: &SdfMaterialKey,
    ) -> Option<(SdfMaterialPublication, Option<ImageBindingIdentity>)> {
        if !self.can_continue_selection(prospective, selected) {
            return None;
        }
        let material = self
            .materials
            .iter()
            .find(|material| &material.input.key == selected)?;
        let StagedFront::Admitted(admission) = &material.front else {
            return None;
        };
        // Recheck the OLD committed K and its actual resource. Revocation yields
        // typed Unavailable, never an old Image passed off as the prospective K.
        admission.publication_for_current(renderer, selected).ok()
    }

    #[cfg(test)]
    pub(crate) fn retained_generation_count(&self) -> usize {
        self.materials.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.materials.is_empty()
    }

    /// Resource-owned acquisition only; the engine must call before the actual
    /// first retained Image reference, after its current Ready/live-mount gate.
    pub(crate) fn retain_image_reference(
        &self,
        current: &SdfMaterialKey,
        identity: ImageBindingIdentity,
    ) -> Result<
        crate::renderer::sdf_frame_custody::SdfImageReference,
        crate::renderer::sdf_frame_custody::SdfFrameCustodyError,
    > {
        use crate::renderer::sdf_image_generation_custody::SdfImageCustodyError;
        let material = self
            .materials
            .iter()
            .find(|material| &material.input.key == current)
            .ok_or(SdfImageCustodyError::IdentityMismatch)?;
        let StagedFront::Admitted(admission) = &material.front else {
            return Err(SdfImageCustodyError::Retired.into());
        };
        if admission.binding().identity() != identity {
            return Err(SdfImageCustodyError::IdentityMismatch.into());
        }
        admission
            .retain_scene_reference(current)
            .map_err(Into::into)
    }

    pub(crate) fn paint_mapping(
        &self,
        current: &SdfMaterialKey,
        identity: ImageBindingIdentity,
        pressed: bool,
    ) -> Option<(RectF, RectF)> {
        let material = self
            .materials
            .iter()
            .find(|material| &material.input.key == current)?;
        let StagedFront::Admitted(admission) = &material.front else {
            return None;
        };
        if admission.binding().identity() != identity {
            return None;
        }
        let mapping = material.mapping.as_ref()?;
        let mut uv = mapping.uv;
        if pressed && mapping.pressed_material.is_some() {
            uv.x = 0.5;
        }
        Some((mapping.coverage, uv))
    }

    pub(crate) fn needs_followup(&self) -> bool {
        self.materials.iter().any(|material| {
            material.retirement_pending
                || material.failure.is_none()
                    && matches!(&material.front, StagedFront::Unadmitted(front) if front.prepared)
        })
    }

    /// Only previously admitted fronts can supply Ready. Pending Frame A fronts
    /// supply no status; actual failures retain their precise resource evidence.
    pub(crate) fn publications_before_paint(
        &self,
        renderer: &mut WgpuRenderer,
        current: &[SdfMaterialFrameInput],
    ) -> Vec<(SdfMaterialPublication, Option<ImageBindingIdentity>)> {
        let mut publications = Vec::new();
        for material in &self.materials {
            let Some(input) = current.iter().find(|input| **input == material.input) else {
                continue;
            };
            let publication = if let StagedFront::Admitted(admission) = &material.front {
                admission.publication_for_current(renderer, &input.key)
            } else if let Some(cause) = material
                .failure
                .as_ref()
                .and_then(StagingFailure::unavailable_cause)
            {
                SdfMaterialPublication::new(
                    &input.key,
                    material.input.key.clone(),
                    None,
                    SdfMaterialStatus::Unavailable { cause },
                )
                .map(|publication| (publication, None))
            } else {
                continue;
            };
            match publication {
                Ok(publication) => publications.push(publication),
                Err(error) => {
                    tracing::error!(?error, owner = ?input.key.owner(), "SDF Frame B evidence rejected");
                }
            }
        }
        publications
    }

    /// Called only at the canonical post-layout, pre-retained-Paint hook.
    pub(crate) fn prepare_before_paint(
        &mut self,
        renderer: &mut WgpuRenderer,
        current: &[SdfMaterialFrameInput],
        selected: &[SdfMaterialKey],
    ) {
        self.materials.retain_mut(|material| {
            if current.contains(&material.input) || selected.contains(&material.input.key) {
                material.retirement_pending = false;
                true
            } else {
                !material.retire_if_ready(renderer)
            }
        });
        let obsolete = self
            .materials
            .iter()
            .any(|material| !current.contains(&material.input));
        for input in current {
            if self
                .materials
                .iter()
                .any(|material| &material.input == input)
            {
                continue;
            }
            if !(input.v2 || input.v3) && obsolete {
                continue;
            }
            // One selected front plus one preparing/retiring generation. Rapid
            // supersession waits for real custody completion, never allocates a tail.
            let retained = self
                .materials
                .iter()
                .filter(|material| {
                    material.input.key.owner() == input.key.owner()
                        && material.input.key.tree_lifetime() == input.key.tree_lifetime()
                })
                .count();
            if retained >= 2 {
                continue;
            }
            let mut material = StagedMaterial {
                input: input.clone(),
                mapping: None,
                front: StagedFront::Unadmitted(UnadmittedFront::default()),
                failure: None,
                retirement_pending: false,
            };
            let preparation = (|| {
                let mapping = MaterialMapping::new(input)?;
                let limit = renderer
                    .gpu_resources()
                    .device
                    .limits()
                    .max_texture_dimension_2d;
                if mapping.extent.width > limit || mapping.extent.height > limit {
                    return Err(PreparationError::InvalidCoverage);
                }
                material.mapping = Some(mapping);
                Ok(())
            })();
            if let Err(error) = preparation {
                tracing::error!(?error, owner = ?input.key.owner(), "SDF preparation input rejected");
                material.failure = Some(StagingFailure::Preparation(error));
            } else if let StagedFront::Unadmitted(front) = &mut material.front {
                match renderer.reserve_sdf_texture(input.key.clone()) {
                    Ok(reservation) => {
                        front.reservation = Some(reservation);
                        let gpu = renderer.gpu_resources();
                        let pipelines = if input.v3 {
                            self.v3_pipelines
                                .get_or_insert_with(|| StaticSdfPipelines::new_v3(&gpu))
                        } else if input.v2 {
                            self.v2_pipelines
                                .get_or_insert_with(|| StaticSdfPipelines::new_v2(&gpu))
                        } else {
                            self.pipelines
                                .get_or_insert_with(|| StaticSdfPipelines::new(&gpu))
                        };
                        let mapping = material.mapping.as_ref().expect("validated mapping");
                        let prepared = (|| {
                            front.producer = Some(
                                CustomRenderPass::new_unpublished(
                                    front
                                        .reservation
                                        .as_ref()
                                        .expect("owned reservation")
                                        .texture_id(),
                                    gpu.clone(),
                                    mapping.extent,
                                )
                                .map_err(PreparationError::Producer)?,
                            );
                            let producer = front.producer.as_mut().expect("retained producer");
                            let uniform =
                                gpu.device
                                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                        label: Some("4E immutable Frame A parameters"),
                                        contents: mapping.material.as_bytes(),
                                        usage: wgpu::BufferUsages::UNIFORM,
                                    });
                            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                                label: Some("4E Frame A material binding"),
                                layout: &pipelines.bindings,
                                entries: &[wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: uniform.as_entire_binding(),
                                }],
                            });
                            let pressed_group = mapping.pressed_material.as_ref().map(|material| {
                                let uniform = gpu.device.create_buffer_init(
                                    &wgpu::util::BufferInitDescriptor {
                                        label: Some("4E immutable Pressed endpoint"),
                                        contents: material.as_bytes(),
                                        usage: wgpu::BufferUsages::UNIFORM,
                                    },
                                );
                                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                                    label: Some("4E Pressed endpoint binding"),
                                    layout: &pipelines.bindings,
                                    entries: &[wgpu::BindGroupEntry {
                                        binding: 0,
                                        resource: uniform.as_entire_binding(),
                                    }],
                                })
                            });
                            let mut frame = producer
                                .begin_frame(Some("4E canonical pre-Paint preparation"))
                                .map_err(PreparationError::Producer)?;
                            {
                                let (encoder, view) = frame.encoder_and_view();
                                let mut pass =
                                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                        label: Some("4E shadow below face"),
                                        color_attachments: &[Some(
                                            wgpu::RenderPassColorAttachment {
                                                view,
                                                resolve_target: None,
                                                ops: wgpu::Operations {
                                                    load: wgpu::LoadOp::Clear(
                                                        wgpu::Color::TRANSPARENT,
                                                    ),
                                                    store: wgpu::StoreOp::Store,
                                                },
                                            },
                                        )],
                                        depth_stencil_attachment: None,
                                        occlusion_query_set: None,
                                        timestamp_writes: None,
                                    });
                                if pressed_group.is_some() {
                                    pass.set_viewport(
                                        0.0,
                                        0.0,
                                        mapping.cell_width as f32,
                                        mapping.extent.height as f32,
                                        0.0,
                                        1.0,
                                    );
                                    pass.set_scissor_rect(
                                        0,
                                        0,
                                        mapping.cell_width,
                                        mapping.extent.height,
                                    );
                                }
                                pass.set_bind_group(0, &group, &[]);
                                pass.set_pipeline(&pipelines.shadow);
                                pass.draw(0..3, 0..1);
                                pass.set_pipeline(&pipelines.face);
                                pass.draw(0..3, 0..1);
                                if let Some(group) = &pressed_group {
                                    pass.set_viewport(
                                        mapping.cell_width as f32,
                                        0.0,
                                        mapping.cell_width as f32,
                                        mapping.extent.height as f32,
                                        0.0,
                                        1.0,
                                    );
                                    pass.set_scissor_rect(
                                        mapping.cell_width,
                                        0,
                                        mapping.cell_width,
                                        mapping.extent.height,
                                    );
                                    pass.set_bind_group(0, group, &[]);
                                    pass.set_pipeline(&pipelines.shadow);
                                    pass.draw(0..3, 0..1);
                                    pass.set_pipeline(&pipelines.face);
                                    pass.draw(0..3, 0..1);
                                }
                            }
                            producer
                                .submit_and_swap_deferred_registration(frame)
                                .map_err(PreparationError::Producer)
                        })();
                        match prepared {
                            Ok(()) => front.prepared = true,
                            Err(error) => {
                                tracing::error!(?error, owner = ?input.key.owner(), "SDF producer preparation failed; front retained");
                                material.failure = Some(StagingFailure::Preparation(error));
                            }
                        }
                    }
                    Err(error) => {
                        tracing::error!(?error, owner = ?input.key.owner(), "SDF reservation rejected");
                        material.failure = Some(StagingFailure::Reservation(error));
                    }
                }
            }
            self.materials.push(material);
        }
    }

    /// Registrar work only: the frozen front was already rendered before Paint.
    /// Retain genuine evidence for Frame B; do not construct/publish Ready here.
    pub(crate) fn admit_after_paint(
        &mut self,
        renderer: &mut WgpuRenderer,
        current: &[SdfMaterialFrameInput],
    ) -> bool {
        let mut changed = false;
        for material in &mut self.materials {
            if material.failure.is_some() || !current.contains(&material.input) {
                continue;
            }
            let StagedFront::Unadmitted(front) = &mut material.front else {
                continue;
            };
            if !front.prepared {
                continue;
            }
            // Registered custody accounts for sampling. Settle the separately
            // tracked producer writes first, including a front never sampled.
            match front
                .producer
                .as_ref()
                .expect("prepared producer")
                .unadmitted_preparation_complete()
            {
                Ok(true) => {}
                Ok(false) => continue,
                Err(error) => {
                    tracing::error!(?error, owner = ?material.input.key.owner(), "SDF preparation completion remains uncertified");
                    material.failure = Some(StagingFailure::Completion(error));
                    changed = true;
                    continue;
                }
            }
            let result = renderer.register_reserved_sdf_front(
                front.reservation.as_ref().expect("prepared reservation"),
                &material.input.key,
                &material.input.key,
                &mut front.producer,
            );
            match result {
                Ok(admission) => {
                    material.front = StagedFront::Admitted(admission);
                    changed = true;
                }
                Err(error) => {
                    tracing::error!(?error, owner = ?material.input.key.owner(), "SDF checked admission failed; resources retained");
                    material.failure = Some(StagingFailure::Admission(error));
                    changed = true;
                }
            }
        }
        changed
    }
}
