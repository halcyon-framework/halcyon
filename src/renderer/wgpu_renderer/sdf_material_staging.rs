//! App-owned staged resources and authenticated Frame B CPU publication evidence.

use super::sdf_image_reservation::{
    SdfAuthenticatedAdmission, SdfTargetEligibility, SdfTargetFailure, SdfTextureReservation,
};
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
use std::sync::Arc;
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

    fn same_content(&self, other: &Self) -> bool {
        self.coverage.size() == other.coverage.size()
            && self.uv == other.uv
            && self.extent == other.extent
            && self.cell_width == other.cell_width
            && self.material.as_bytes() == other.material.as_bytes()
            && self
                .pressed_material
                .as_ref()
                .map(StaticSdfMaterial::as_bytes)
                == other
                    .pressed_material
                    .as_ref()
                    .map(StaticSdfMaterial::as_bytes)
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
    // Publish the current destination atomically with its exact eligibility.
    // The original mapping/input/admission remain immutable production evidence.
    eligibility: Option<(SdfTargetEligibility, MaterialMapping)>,
    window_failure: Option<SdfTargetFailure>,
    requires_eligibility: bool,
    retirement_started: bool,
}

impl StagedMaterial {
    fn matches_input(&self, input: &SdfMaterialFrameInput, preparation: &Arc<()>) -> bool {
        !self.retirement_started
            && ((!self.requires_eligibility && self.input == *input)
                || self
                    .eligibility
                    .as_ref()
                    .is_some_and(|(e, _)| e.matches(&input.key, preparation))
                || self
                    .window_failure
                    .as_ref()
                    .is_some_and(|f| f.matches(&input.key, preparation)))
    }

    fn matches_key(&self, key: &SdfMaterialKey, preparation: &Arc<()>) -> bool {
        !self.retirement_started
            && ((!self.requires_eligibility && self.input.key == *key)
                || self
                    .eligibility
                    .as_ref()
                    .is_some_and(|(e, _)| e.matches(key, preparation)))
    }

    fn qualify_window_extent(
        &mut self,
        renderer: &mut WgpuRenderer,
        current: &[SdfMaterialFrameInput],
        preparation: &Arc<()>,
    ) {
        // A new publication expires BOTH eligibility and its destination mapping.
        self.eligibility = None;
        self.window_failure = None;
        if self.failure.is_some() || self.retirement_started {
            return;
        }
        let StagedFront::Admitted(admission) = &self.front else {
            return;
        };
        let Some(mapping) = &self.mapping else { return };
        let Some(input) = current.iter().find(|input| {
            self.input.key.same_content_geometry_basis(&input.key)
                && self.input.dark == input.dark
                && self.input.v2 == input.v2
                && self.input.v3 == input.v3
                && (input.v3
                    || (self.input.pressed == input.pressed
                        && self.input.request_revision == input.request_revision))
        }) else {
            return;
        };
        if !self.requires_eligibility && self.input.key == input.key {
            return;
        }
        self.requires_eligibility = true;
        let metrics = input.key.metrics();
        let limit = renderer
            .gpu_resources()
            .device
            .limits()
            .max_texture_dimension_2d;
        if metrics.target_physical_extent.width > limit
            || metrics.target_physical_extent.height > limit
        {
            return;
        }
        let Ok(current_mapping) = MaterialMapping::new(input) else {
            return;
        };
        if !mapping.same_content(&current_mapping) {
            return;
        }
        match admission.certify_window_extent(renderer, &input.key, preparation) {
            Ok(eligibility) => self.eligibility = Some((eligibility, current_mapping)),
            Err(
                crate::renderer::sdf_material_status::SdfMaterialRejection::BindingUnavailable(_),
            ) => {
                self.window_failure = admission
                    .window_failure(renderer, &input.key, preparation)
                    .ok();
            }
            Err(_) => {}
        }
    }

    fn retire_if_ready(&mut self, renderer: &mut WgpuRenderer) -> bool {
        self.retirement_started = true;
        self.eligibility = None;
        self.window_failure = None;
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
    preparation: Arc<()>,
    #[cfg(test)]
    preparation_totals: (u64, u128),
}

impl SdfMaterialStaging {
    /// Continuation within one still-selected stateful profile, never a new K.
    pub(crate) fn can_continue_selection(
        &self,
        prospective: &SdfMaterialFrameInput,
        selected: &SdfMaterialKey,
    ) -> bool {
        self.materials.iter().any(|material| {
            !material.retirement_started
                && !material.requires_eligibility
                && &material.input.key == selected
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

    #[cfg(test)]
    pub(crate) fn preparation_totals_for_test(&self) -> (u64, u128) {
        self.preparation_totals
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
            .find(|material| material.matches_key(current, &self.preparation))
            .ok_or(SdfImageCustodyError::IdentityMismatch)?;
        let StagedFront::Admitted(admission) = &material.front else {
            return Err(SdfImageCustodyError::Retired.into());
        };
        if admission.binding().identity() != identity {
            return Err(SdfImageCustodyError::IdentityMismatch.into());
        }
        if !material.requires_eligibility && &material.input.key == current {
            admission
                .retain_scene_reference(current)
                .map_err(Into::into)
        } else {
            let (eligibility, _) = material
                .eligibility
                .as_ref()
                .ok_or(SdfImageCustodyError::IdentityMismatch)?;
            admission
                .retain_eligible_reference(current, eligibility, &self.preparation)
                .map_err(Into::into)
        }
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
            .find(|material| material.matches_key(current, &self.preparation))?;
        let StagedFront::Admitted(admission) = &material.front else {
            return None;
        };
        if admission.binding().identity() != identity {
            return None;
        }
        let mapping = if !material.requires_eligibility && &material.input.key == current {
            material.mapping.as_ref()?
        } else {
            // The matching certificate and this finite current mapping were
            // published together. Never translate/reuse the original coverage.
            &material.eligibility.as_ref()?.1
        };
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
            let Some(input) = current
                .iter()
                .find(|input| material.matches_input(input, &self.preparation))
            else {
                continue;
            };
            let publication = if let StagedFront::Admitted(admission) = &material.front {
                if !material.requires_eligibility && material.input == *input {
                    admission.publication_for_current(renderer, &input.key)
                } else if let Some(failure) = material
                    .window_failure
                    .as_ref()
                    .filter(|failure| failure.matches(&input.key, &self.preparation))
                {
                    Ok((failure.publication(), Some(admission.binding().identity())))
                } else {
                    admission.publication_for_eligibility(
                        renderer,
                        &input.key,
                        material
                            .eligibility
                            .as_ref()
                            .map(|(eligibility, _)| eligibility)
                            .expect("matched current eligibility"),
                        &self.preparation,
                    )
                }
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
        // A fresh bounded publication rejects replay even when K or App attempt
        // values repeat. It is resource evidence, never widget/paint state.
        self.preparation = Arc::new(());
        for material in &mut self.materials {
            material.qualify_window_extent(renderer, current, &self.preparation);
        }
        self.materials.retain_mut(|material| {
            if !material.retirement_started
                && (current
                    .iter()
                    .any(|input| material.matches_input(input, &self.preparation))
                    || selected.contains(&material.input.key))
            {
                material.retirement_pending = false;
                true
            } else {
                !material.retire_if_ready(renderer)
            }
        });
        let obsolete = self.materials.iter().any(|material| {
            !current
                .iter()
                .any(|input| material.matches_input(input, &self.preparation))
        });
        for input in current {
            if self
                .materials
                .iter()
                .any(|material| material.matches_input(input, &self.preparation))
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
            #[cfg(test)]
            let preparation_started = std::time::Instant::now();
            let mut material = StagedMaterial {
                input: input.clone(),
                mapping: None,
                front: StagedFront::Unadmitted(UnadmittedFront::default()),
                failure: None,
                window_failure: None,
                retirement_pending: false,
                eligibility: None,
                requires_eligibility: false,
                retirement_started: false,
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
            #[cfg(test)]
            if matches!(&material.front, StagedFront::Unadmitted(front) if front.prepared) {
                self.preparation_totals.0 += 1;
                self.preparation_totals.1 += preparation_started.elapsed().as_nanos();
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
            if material.failure.is_some()
                || material.retirement_started
                || !current.contains(&material.input)
            {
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

#[cfg(test)]
mod window_eligibility_tests {
    use super::*;
    use crate::compositor::{Compositor, SceneKey};
    use crate::core::widget_tree::WidgetTree;
    use crate::renderer::custom_render_prepare::CustomRenderTargetSnapshot;
    use crate::renderer::pixel_coverage::PhysicalExtent;
    use crate::renderer::sdf_material_status::SdfMaterialRevision;
    use crate::widgets::label::Label;

    fn inputs() -> (WidgetTree, SdfMaterialFrameInput, SdfMaterialFrameInput) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("material")), None, 0);
        let owner = tree.node(root).unwrap().id;
        let viewport = RectF::new(0.0, 0.0, 200.0, 120.0);
        let face = RectF::new(30.0, 30.0, 84.0, 30.0);
        let mut compositor = Compositor::new(viewport);
        let surface = compositor.create_surface(0, viewport, SceneKey::BASE);
        let input = |width| {
            let metrics =
                CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(width, 180), 1.0)
                    .unwrap()
                    .metrics_for(face, viewport)
                    .unwrap();
            SdfMaterialFrameInput {
                key: SdfMaterialKey::new(
                    tree.snapshot_tree_lifetime(),
                    owner,
                    surface,
                    SdfMaterialRevision::initial(),
                    metrics,
                )
                .unwrap(),
                request_revision: SdfMaterialRevision::initial(),
                dark: false,
                v2: false,
                v3: true,
                pressed: false,
            }
        };
        let a = input(320);
        let b = input(360);
        (tree, a, b)
    }

    #[test]
    fn sdf_window_eligibility_keeps_full_key_and_content_boundaries() {
        let (_tree, a, b) = inputs();
        assert_ne!(a.key, b.key);
        assert!(a.key.same_content_geometry_basis(&b.key));
        let mapping = MaterialMapping::new(&a).unwrap();
        assert!(mapping.same_content(&MaterialMapping::new(&b).unwrap()));
        let mut changed_material = b.clone();
        changed_material.dark = true;
        assert!(!mapping.same_content(&MaterialMapping::new(&changed_material).unwrap()));
        let metrics = b.key.metrics();
        for (face, viewport) in [
            (
                RectF::new(30.25, 31.5, 84.0, 30.0),
                metrics.final_logical_viewport,
            ),
            (
                metrics.final_logical_rect,
                RectF::new(0.0, 0.0, 200.0, 44.0),
            ),
        ] {
            let target = CustomRenderTargetSnapshot::new(
                metrics.surface_id,
                metrics.target_physical_extent,
                metrics.scale_factor,
            )
            .unwrap()
            .metrics_for(face, viewport)
            .unwrap();
            let changed = SdfMaterialKey::new(
                b.key.tree_lifetime().clone(),
                b.key.owner(),
                target.surface_id,
                b.key.revision(),
                target,
            )
            .unwrap();
            assert_ne!(a.key, changed, "placement and clip remain part of full K");
            assert!(a.key.same_content_geometry_basis(&changed));
            let mut input = b.clone();
            input.key = changed;
            let current_mapping = MaterialMapping::new(&input).unwrap();
            assert!(mapping.same_content(&current_mapping));
            assert_eq!(
                current_mapping.coverage.x - mapping.coverage.x,
                face.x - 30.0
            );
            assert_eq!(
                current_mapping.coverage.y - mapping.coverage.y,
                face.y - 30.0
            );
        }
        for (face, scale) in [
            (RectF::new(30.0, 30.0, 85.0, 30.0), 1.0),
            (metrics.final_logical_rect, 2.0),
        ] {
            let target = CustomRenderTargetSnapshot::new(
                metrics.surface_id,
                metrics.target_physical_extent,
                scale,
            )
            .unwrap()
            .metrics_for(face, metrics.final_logical_viewport)
            .unwrap();
            let changed = SdfMaterialKey::new(
                b.key.tree_lifetime().clone(),
                b.key.owner(),
                target.surface_id,
                b.key.revision(),
                target,
            )
            .unwrap();
            assert!(!a.key.same_content_geometry_basis(&changed));
            let mut input = b.clone();
            input.key = changed;
            assert!(!mapping.same_content(&MaterialMapping::new(&input).unwrap()));
        }
    }

    #[test]
    fn sdf_window_eligibility_never_admits_cancelled_cold_aba() {
        let (_tree, a, b) = inputs();
        let mut renderer =
            pollster::block_on(WgpuRenderer::new_headless()).expect("real renderer required");
        let mut staging = SdfMaterialStaging::default();
        staging.prepare_before_paint(&mut renderer, std::slice::from_ref(&a), &[]);
        let StagedFront::Unadmitted(front) = &staging.materials[0].front else {
            panic!("cold preparation must remain unadmitted");
        };
        let obsolete_id = front.reservation.as_ref().unwrap().texture_id();
        assert!(
            staging
                .publications_before_paint(&mut renderer, std::slice::from_ref(&a))
                .is_empty()
        );
        staging.prepare_before_paint(&mut renderer, std::slice::from_ref(&b), &[]);
        for _ in 0..4 {
            renderer
                .gpu_resources()
                .device
                .poll(wgpu::PollType::Wait)
                .unwrap();
            staging.prepare_before_paint(&mut renderer, std::slice::from_ref(&a), &[]);
            staging.admit_after_paint(&mut renderer, std::slice::from_ref(&a));
            assert!(!renderer.image_textures.contains_key(&obsolete_id));
            if !staging
                .publications_before_paint(&mut renderer, std::slice::from_ref(&a))
                .is_empty()
            {
                break;
            }
        }
        let publications =
            staging.publications_before_paint(&mut renderer, std::slice::from_ref(&a));
        let Some((publication, _)) = publications.first() else {
            panic!("a fresh cold generation must eventually complete");
        };
        let SdfMaterialStatus::Ready { binding } = publication.status() else {
            panic!("fresh generation must be Ready");
        };
        assert_ne!(binding.identity().texture_id(), obsolete_id);
        staging.prepare_before_paint(&mut renderer, &[], &[]);
        assert!(
            staging.is_empty(),
            "unused generations must retire by actual completion"
        );
    }
}
