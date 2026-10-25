//! Private registrar capability; no App admission or Button consumer is wired.

use super::*;
use crate::renderer::custom_render_pass::{
    CustomRenderPass, CustomRenderPassError, UnadmittedPreparationError,
};
use crate::renderer::image_binding::{ImageAdmissionError, ImageBinding, ImageBindingIdentity};
use crate::renderer::sdf_image_generation_custody::{
    SdfImageGenerationCustody, SdfImageRetirementCertificate, SdfMaterialProducerRecord,
    SdfMaterialProducerRecordError,
};
use crate::renderer::sdf_material_status::SdfMaterialKey;

#[derive(Debug)]
pub(in crate::renderer) enum SdfReservationError {
    Exhausted,
    ReservationMismatch,
    KeyMismatch,
    AlreadyRegistered,
    MissingProducer,
    ProducerMismatch,
    QueuedMutation,
    Front(CustomRenderPassError),
    Admission(ImageAdmissionError),
    Preparation(UnadmittedPreparationError),
}

#[derive(Clone)]
pub(in crate::renderer) struct SdfTextureReservation {
    texture_id: u64,
    key: SdfMaterialKey,
    proof: Arc<()>,
}

impl SdfTextureReservation {
    pub(in crate::renderer) fn texture_id(&self) -> u64 {
        self.texture_id
    }
    pub(in crate::renderer) fn key(&self) -> &SdfMaterialKey {
        &self.key
    }
}

pub(super) struct SdfReservationState {
    key: SdfMaterialKey,
    proof: Arc<()>,
    registered: Option<ImageBindingIdentity>,
}

/// Constructible only by actual checked registration, not an ordinary mailbox.
pub(in crate::renderer) struct SdfAuthenticatedAdmission {
    key: SdfMaterialKey,
    binding: ImageBinding,
    generation: SdfImageGenerationCustody,
}

impl SdfAuthenticatedAdmission {
    pub(in crate::renderer) fn binding(&self) -> &ImageBinding {
        &self.binding
    }

    pub(in crate::renderer) fn retain_scene_reference(
        &self,
        current: &SdfMaterialKey,
    ) -> Result<
        crate::renderer::sdf_frame_custody::SdfImageReference,
        crate::renderer::sdf_image_generation_custody::SdfImageCustodyError,
    > {
        use crate::renderer::sdf_image_generation_custody::SdfImageCustodyError;
        if current != &self.key {
            return Err(SdfImageCustodyError::Reservation(
                SdfReservationError::KeyMismatch,
            ));
        }
        Ok(crate::renderer::sdf_frame_custody::SdfImageReference::new(
            self.key.clone(),
            self.generation.acquire()?,
        ))
    }

    /// Read only authenticated, previously completed admission at Frame B's cutoff.
    pub(in crate::renderer) fn publication_for_current(
        &self,
        renderer: &mut WgpuRenderer,
        current: &SdfMaterialKey,
    ) -> Result<
        (
            crate::renderer::sdf_material_status::SdfMaterialPublication,
            Option<ImageBindingIdentity>,
        ),
        crate::renderer::sdf_material_status::SdfMaterialRejection,
    > {
        use crate::renderer::sdf_material_status::{
            SdfMaterialPublication, SdfMaterialRejection, SdfMaterialStatus,
            SdfMaterialUnavailableCause,
        };

        if &self.key != current {
            return Err(SdfMaterialRejection::KeyMismatch);
        }
        let identity = self.binding.identity();
        let revoked = |cause| SdfMaterialStatus::Unavailable {
            cause: SdfMaterialUnavailableCause::BindingRevoked {
                withdrawn: identity,
                cause,
            },
        };
        let status = match self.binding.availability() {
            Ok(()) => {
                let registered = renderer.admit_image(identity.texture_id());
                match registered {
                    Ok(registered) if registered.identity() == identity => {
                        SdfMaterialStatus::Ready {
                            binding: self.binding.clone(),
                        }
                    }
                    other => match self.binding.availability() {
                        Err(cause) => revoked(cause),
                        Ok(()) => {
                            return Err(if other.is_ok() {
                                SdfMaterialRejection::BindingIdentityMismatch
                            } else {
                                SdfMaterialRejection::MissingEvidence
                            });
                        }
                    },
                }
            }
            Err(cause) => revoked(cause),
        };
        let publication =
            match SdfMaterialPublication::new(current, self.key.clone(), Some(identity), status) {
                // A failure observed during final Ready validation is still before
                // commit; preserve that exact withdrawn generation and real cause.
                Err(SdfMaterialRejection::BindingUnavailable(cause)) => {
                    SdfMaterialPublication::new(
                        current,
                        self.key.clone(),
                        Some(identity),
                        revoked(cause),
                    )?
                }
                other => other?,
            };
        Ok((publication, Some(identity)))
    }

    pub(in crate::renderer) fn retire_if_ready(
        &mut self,
        renderer: &mut WgpuRenderer,
    ) -> Result<bool, crate::renderer::sdf_image_generation_custody::SdfImageCustodyError> {
        self.generation.retire_if_ready(renderer)
    }

    pub(in crate::renderer) fn into_material_record(
        self,
        current: &SdfMaterialKey,
    ) -> Result<
        SdfMaterialProducerRecord,
        (SdfMaterialProducerRecordError, SdfImageGenerationCustody),
    > {
        SdfMaterialProducerRecord::from_admitted_generation(current, self.key, self.generation)
    }
}

impl WgpuRenderer {
    /// Reserve K before producer construction; bind its frozen front once at
    /// checked registration. Pending reservation alone is never Ready.
    pub(in crate::renderer) fn reserve_sdf_texture(
        &mut self,
        key: SdfMaterialKey,
    ) -> Result<SdfTextureReservation, SdfReservationError> {
        let removals = self
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let entries = self
            .pending_registrations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let rgba8 = self.pending_rgba8_registrations.get().map(|queue| {
            queue
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner())
        });
        let mut candidate = self
            .next_sdf_texture_id
            .ok_or(SdfReservationError::Exhausted)?;
        loop {
            let next = candidate.checked_add(1);
            let occupied = self.image_textures.contains_key(&candidate)
                || self.protected_sdf_texture_ids.contains(&candidate)
                || self.sdf_texture_reservations.contains_key(&candidate)
                || removals.iter().any(|entry| entry.texture_id == candidate)
                || entries.iter().any(|entry| entry.texture_id == candidate)
                || rgba8
                    .as_ref()
                    .and_then(|pending| pending.items.as_ref())
                    .is_some_and(|items| {
                        items
                            .iter()
                            .any(|entry| entry.admission.texture_id == candidate)
                    });
            self.next_sdf_texture_id = next;
            if !occupied {
                let proof = Arc::new(());
                self.sdf_texture_reservations.insert(
                    candidate,
                    SdfReservationState {
                        key: key.clone(),
                        proof: proof.clone(),
                        registered: None,
                    },
                );
                assert!(self.protected_sdf_texture_ids.insert(candidate));
                return Ok(SdfTextureReservation {
                    texture_id: candidate,
                    key,
                    proof,
                });
            }
            candidate = next.ok_or(SdfReservationError::Exhausted)?;
        }
    }

    fn checked_sdf_reservation(
        &self,
        reservation: &SdfTextureReservation,
        current: &SdfMaterialKey,
    ) -> Result<&SdfReservationState, SdfReservationError> {
        let state = self
            .sdf_texture_reservations
            .get(&reservation.texture_id)
            .ok_or(SdfReservationError::ReservationMismatch)?;
        if !self
            .protected_sdf_texture_ids
            .contains(&reservation.texture_id)
            || !Arc::ptr_eq(&state.proof, &reservation.proof)
        {
            return Err(SdfReservationError::ReservationMismatch);
        }
        if &state.key != current || &reservation.key != current {
            return Err(SdfReservationError::KeyMismatch);
        }
        Ok(state)
    }

    /// Resource-owner call at the admitted registrar boundary, after this front's
    /// writes on the baseline queue. No registration drain or Widget phase runs here.
    /// On error the caller keeps its producer and reservation; no front is dropped.
    pub(in crate::renderer) fn register_reserved_sdf_front(
        &mut self,
        reservation: &SdfTextureReservation,
        current: &SdfMaterialKey,
        prepared: &SdfMaterialKey,
        producer: &mut Option<CustomRenderPass>,
    ) -> Result<SdfAuthenticatedAdmission, SdfReservationError> {
        let state = self.checked_sdf_reservation(reservation, current)?;
        if prepared != current {
            return Err(SdfReservationError::KeyMismatch);
        }
        if state.registered.is_some() || self.image_textures.contains_key(&reservation.texture_id) {
            return Err(SdfReservationError::AlreadyRegistered);
        }
        let source = producer
            .as_ref()
            .ok_or(SdfReservationError::MissingProducer)?;
        let gpu = self.gpu_resources();
        if source.texture_id() != reservation.texture_id || !source.uses_baseline_resources(&gpu) {
            return Err(SdfReservationError::ProducerMismatch);
        }
        {
            let removals = self
                .pending_unregistrations
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let entries = self
                .pending_registrations
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let rgba8 = self.pending_rgba8_registrations.get().map(|queue| {
                queue
                    .pending
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
            });
            if removals
                .iter()
                .any(|entry| entry.texture_id == reservation.texture_id)
                || entries
                    .iter()
                    .any(|entry| entry.texture_id == reservation.texture_id)
                || rgba8
                    .as_ref()
                    .and_then(|pending| pending.items.as_ref())
                    .is_some_and(|items| {
                        items
                            .iter()
                            .any(|entry| entry.admission.texture_id == reservation.texture_id)
                    })
            {
                return Err(SdfReservationError::QueuedMutation);
            }
        }
        let front = source
            .front_registration()
            .map_err(SdfReservationError::Front)?;
        let sampler = if front.nearest {
            &self.nearest_sampler
        } else {
            &self.image_sampler
        };
        let bind_group = Self::create_image_bind_group(
            &self.device,
            &self.image_bind_group_layout,
            &front.view,
            sampler,
            &self.rounded_clip_buffer,
        );
        let generation = crate::renderer::image_binding::next_image_generation();
        let identity = ImageBindingIdentity::new(reservation.texture_id, generation);
        // Never call a public guarded registrar or replace an occupied entry.
        match self.image_textures.entry(reservation.texture_id) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(ImageTextureEntry {
                    _texture: None,
                    view: front.view,
                    sampling: if front.nearest {
                        ImageSampling::Nearest
                    } else {
                        ImageSampling::Linear
                    },
                    bind_group,
                    generation,
                    admission: None,
                });
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                return Err(SdfReservationError::AlreadyRegistered);
            }
        }
        self.sdf_texture_reservations
            .get_mut(&reservation.texture_id)
            .expect("validated exclusive reservation")
            .registered = Some(identity);
        let binding = self
            .admit_image(reservation.texture_id)
            .map_err(SdfReservationError::Admission)?;
        if binding.identity() != identity {
            return Err(SdfReservationError::ReservationMismatch);
        }
        binding.availability().map_err(|cause| {
            SdfReservationError::Admission(ImageAdmissionError::Unavailable(cause))
        })?;
        let generation = SdfImageGenerationCustody::new_reserved(
            producer.take().expect("validated owned frozen producer"),
            binding.clone(),
            &gpu,
            reservation.clone(),
        );
        Ok(SdfAuthenticatedAdmission {
            key: current.clone(),
            binding,
            generation,
        })
    }

    /// Abort only a never-admitted reservation. Pending work and all errors retain
    /// the producer and reservation; no Image-generation certificate is fabricated.
    pub(in crate::renderer) fn abort_unadmitted_sdf_reservation(
        &mut self,
        reservation: &SdfTextureReservation,
        current: &SdfMaterialKey,
        producer: &mut Option<CustomRenderPass>,
    ) -> Result<bool, SdfReservationError> {
        let state = self.checked_sdf_reservation(reservation, current)?;
        if state.registered.is_some() || self.image_textures.contains_key(&reservation.texture_id) {
            return Err(SdfReservationError::AlreadyRegistered);
        }
        if let Some(source) = producer.as_ref() {
            if source.texture_id() != reservation.texture_id
                || !source.uses_baseline_resources(&self.gpu_resources())
            {
                return Err(SdfReservationError::ProducerMismatch);
            }
            if !source
                .unadmitted_preparation_complete()
                .map_err(SdfReservationError::Preparation)?
            {
                return Ok(false);
            }
        }
        // Poll before locking: device callbacks may themselves enqueue mutations.
        let removals = self
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let entries = self
            .pending_registrations
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let rgba8 = self.pending_rgba8_registrations.get().map(|queue| {
            queue
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner())
        });
        let state = self.checked_sdf_reservation(reservation, current)?;
        if state.registered.is_some() || self.image_textures.contains_key(&reservation.texture_id) {
            return Err(SdfReservationError::AlreadyRegistered);
        }
        if removals
            .iter()
            .any(|entry| entry.texture_id == reservation.texture_id)
            || entries
                .iter()
                .any(|entry| entry.texture_id == reservation.texture_id)
            || rgba8
                .as_ref()
                .and_then(|pending| pending.items.as_ref())
                .is_some_and(|items| {
                    items
                        .iter()
                        .any(|entry| entry.admission.texture_id == reservation.texture_id)
                })
        {
            return Err(SdfReservationError::QueuedMutation);
        }
        self.sdf_texture_reservations
            .remove(&reservation.texture_id);
        self.protected_sdf_texture_ids
            .remove(&reservation.texture_id);
        drop(rgba8);
        drop(entries);
        drop(removals);
        // This exclusive renderer call cannot install an Image between the
        // checked metadata release and the now-harmless bare-ID unregister.
        if let Some(source) = producer.take() {
            source.destroy(self);
        }
        Ok(true)
    }

    /// Only C1 can mint this certificate, after closing acquisition and observing
    /// zero CPU custody and all submitted sampling completions.
    pub(in crate::renderer) fn retire_reserved_sdf_generation(
        &mut self,
        reservation: &SdfTextureReservation,
        certificate: &SdfImageRetirementCertificate,
        producer: &mut Option<CustomRenderPass>,
    ) -> Result<(), SdfReservationError> {
        let state = self.checked_sdf_reservation(reservation, reservation.key())?;
        if state.registered != Some(certificate.identity())
            || self
                .admit_image(reservation.texture_id)
                .map_err(SdfReservationError::Admission)?
                .identity()
                != certificate.identity()
        {
            return Err(SdfReservationError::ReservationMismatch);
        }
        let source = producer
            .as_ref()
            .ok_or(SdfReservationError::MissingProducer)?;
        if source.texture_id() != reservation.texture_id {
            return Err(SdfReservationError::ProducerMismatch);
        }
        let entry = self
            .image_textures
            .remove(&reservation.texture_id)
            .expect("validated current generation");
        self.current_preparation = None;
        entry.revoke(crate::renderer::image_binding::ImageBindingFailure::Unregistered);
        self.sdf_texture_reservations
            .remove(&reservation.texture_id);
        self.protected_sdf_texture_ids
            .remove(&reservation.texture_id);
        // The certified entry is already withdrawn. Existing destroy now performs
        // its harmless no-op unregister before releasing the actual textures.
        producer
            .take()
            .expect("validated retained producer")
            .destroy(self);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::{Compositor, SceneKey};
    use crate::core::scene::SceneBuilder;
    use crate::core::widget_tree::WidgetTree;
    use crate::renderer::custom_render_prepare::CustomRenderTargetSnapshot;
    use crate::renderer::image_binding::ImageBindingFailure;
    use crate::renderer::sdf_material_status::{SdfMaterialRevision, SdfMaterialStatus};
    use crate::widgets::label::Label;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn sdf_unadmitted_reservation_abort_certifies_preparation_completion() {
        struct RetainOnFailure(Option<CustomRenderPass>);
        impl Drop for RetainOnFailure {
            fn drop(&mut self) {
                if let Some(producer) = self.0.take() {
                    std::mem::forget(producer);
                }
            }
        }

        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
        let gpu = renderer.gpu_resources();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("abort owner")), None, 0);
        let rect = RectF::new(0.0, 0.0, 16.0, 16.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        renderer
            .register_headless_render_target(surface, (16, 16), 1.0)
            .unwrap();
        let metrics = renderer
            .custom_render_target_snapshot(surface)
            .unwrap()
            .metrics_for(rect, rect)
            .unwrap();
        let key = SdfMaterialKey::new(
            tree.snapshot_tree_lifetime(),
            tree.node(root).unwrap().id,
            surface,
            SdfMaterialRevision::initial(),
            metrics,
        )
        .unwrap();
        let stale = SdfMaterialKey::new(
            tree.snapshot_tree_lifetime(),
            tree.node(root).unwrap().id,
            surface,
            SdfMaterialRevision::initial().checked_increment().unwrap(),
            metrics,
        )
        .unwrap();
        renderer.register_image_rgba8_srgb(42, 1, 1, &[255; 4]);
        let ordinary = renderer.admit_image(42).unwrap();

        let empty = renderer.reserve_sdf_texture(key.clone()).unwrap();
        let mut absent = None;
        assert!(matches!(
            renderer.abort_unadmitted_sdf_reservation(&empty, &stale, &mut absent),
            Err(SdfReservationError::KeyMismatch)
        ));
        assert!(
            renderer
                .protected_sdf_texture_ids
                .contains(&empty.texture_id())
        );
        let mut foreign_renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
        let foreign = foreign_renderer.reserve_sdf_texture(key.clone()).unwrap();
        assert_eq!(empty.texture_id(), foreign.texture_id());
        assert!(matches!(
            renderer.abort_unadmitted_sdf_reservation(&foreign, &key, &mut absent),
            Err(SdfReservationError::ReservationMismatch)
        ));
        assert!(
            foreign_renderer
                .abort_unadmitted_sdf_reservation(&foreign, &key, &mut absent)
                .unwrap()
        );
        assert!(
            renderer
                .abort_unadmitted_sdf_reservation(&empty, &key, &mut absent)
                .unwrap()
        );
        assert!(
            !renderer
                .protected_sdf_texture_ids
                .contains(&empty.texture_id())
        );
        assert!(
            !renderer
                .sdf_texture_reservations
                .contains_key(&empty.texture_id())
        );
        assert!(matches!(
            renderer.abort_unadmitted_sdf_reservation(&empty, &key, &mut absent),
            Err(SdfReservationError::ReservationMismatch)
        ));

        let reserved = renderer.reserve_sdf_texture(key.clone()).unwrap();
        let mut producer = RetainOnFailure(Some(
            CustomRenderPass::new_unpublished(
                reserved.texture_id(),
                gpu.clone(),
                PhysicalRect::new(0, 0, 16, 16),
            )
            .unwrap(),
        ));
        let mut frame = producer
            .0
            .as_ref()
            .unwrap()
            .begin_frame(Some("unadmitted preparation"))
            .unwrap();
        {
            let (encoder, view) = frame.encoder_and_view();
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("actual unadmitted front write"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }
        assert!(
            !renderer
                .abort_unadmitted_sdf_reservation(&reserved, &key, &mut producer.0)
                .unwrap()
        );
        assert!(producer.0.is_some());
        producer
            .0
            .as_mut()
            .unwrap()
            .submit_and_swap_deferred_registration(frame)
            .unwrap();
        let completion = producer
            .0
            .as_ref()
            .unwrap()
            .unadmitted_completion_for_test()
            .unwrap();
        assert!(matches!(
            renderer.abort_unadmitted_sdf_reservation(&reserved, &stale, &mut producer.0),
            Err(SdfReservationError::KeyMismatch)
        ));
        assert!(producer.0.is_some());

        gpu.pending_registrations
            .lock()
            .unwrap()
            .push(producer.0.as_ref().unwrap().front_registration().unwrap());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match renderer.abort_unadmitted_sdf_reservation(&reserved, &key, &mut producer.0) {
                Err(SdfReservationError::QueuedMutation) => break,
                Ok(false) => {
                    assert!(producer.0.is_some());
                    assert!(
                        renderer
                            .protected_sdf_texture_ids
                            .contains(&reserved.texture_id())
                    );
                    assert!(
                        std::time::Instant::now() < deadline,
                        "preparation completion was not observed"
                    );
                    std::thread::yield_now();
                }
                other => panic!("unexpected queued-front abort result: {other:?}"),
            }
        }
        assert_eq!(gpu.pending_registrations.lock().unwrap().len(), 1);
        assert!(producer.0.is_some());
        gpu.pending_registrations
            .lock()
            .unwrap()
            .retain(|entry| entry.texture_id != reserved.texture_id());
        let queued = producer
            .0
            .as_ref()
            .unwrap()
            .begin_frame(Some("cancelled future preparation"))
            .unwrap();
        assert!(
            !renderer
                .abort_unadmitted_sdf_reservation(&reserved, &key, &mut producer.0)
                .unwrap()
        );
        assert!(
            renderer
                .protected_sdf_texture_ids
                .contains(&reserved.texture_id())
        );
        assert!(matches!(
            renderer.admit_image(reserved.texture_id()),
            Err(ImageAdmissionError::MissingRegistration(_))
        ));
        drop(queued);
        loop {
            if renderer
                .abort_unadmitted_sdf_reservation(&reserved, &key, &mut producer.0)
                .unwrap()
            {
                assert!(completion.load(std::sync::atomic::Ordering::Acquire));
                break;
            }
            assert!(producer.0.is_some());
            assert!(
                renderer
                    .protected_sdf_texture_ids
                    .contains(&reserved.texture_id())
            );
            assert!(
                std::time::Instant::now() < deadline,
                "preparation completion was not observed"
            );
            std::thread::yield_now();
        }
        assert!(producer.0.is_none());
        assert!(
            !renderer
                .protected_sdf_texture_ids
                .contains(&reserved.texture_id())
        );
        assert!(
            !renderer
                .sdf_texture_reservations
                .contains_key(&reserved.texture_id())
        );
        assert_eq!(ordinary.availability(), Ok(()));

        let registered = renderer.reserve_sdf_texture(key.clone()).unwrap();
        let mut admitted_source = RetainOnFailure(Some(
            CustomRenderPass::new_unpublished(
                registered.texture_id(),
                gpu.clone(),
                PhysicalRect::new(0, 0, 16, 16),
            )
            .unwrap(),
        ));
        let frame = admitted_source
            .0
            .as_ref()
            .unwrap()
            .begin_frame(Some("registered control"))
            .unwrap();
        admitted_source
            .0
            .as_mut()
            .unwrap()
            .submit_and_swap_deferred_registration(frame)
            .unwrap();
        let receipt = renderer
            .register_reserved_sdf_front(&registered, &key, &key, &mut admitted_source.0)
            .unwrap();
        let binding = receipt.binding().clone();
        assert!(matches!(
            renderer.abort_unadmitted_sdf_reservation(&registered, &key, &mut admitted_source.0),
            Err(SdfReservationError::AlreadyRegistered)
        ));
        assert_eq!(binding.availability(), Ok(()));
        assert_eq!(
            renderer
                .admit_image(registered.texture_id())
                .unwrap()
                .identity(),
            binding.identity()
        );
        let mut record = match receipt.into_material_record(&key) {
            Ok(record) => record,
            Err(_) => panic!("actual registered generation rejected"),
        };
        assert!(record.retire_if_ready(&mut renderer).unwrap());
        assert_eq!(
            binding.availability(),
            Err(ImageBindingFailure::Unregistered)
        );
        assert_eq!(ordinary.availability(), Ok(()));
        renderer.register_image_rgba8_srgb(42, 1, 1, &[0, 0, 0, 255]);
        assert_eq!(ordinary.availability(), Err(ImageBindingFailure::Replaced));
        renderer.unregister_image(42);
    }

    #[test]
    fn sdf_reservation_authenticates_front_and_preserves_generations() {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
        let gpu = renderer.gpu_resources();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("reservation fixture")), None, 0);
        let rect = RectF::new(0.0, 0.0, 120.0, 30.0);
        let mut compositor = Compositor::new(rect);
        let surface = compositor.create_surface(0, rect, SceneKey::BASE);
        let metrics = CustomRenderTargetSnapshot::new(surface, PhysicalExtent::new(120, 30), 1.0)
            .unwrap()
            .metrics_for(rect, rect)
            .unwrap();
        let revision = SdfMaterialRevision::initial();
        let key = SdfMaterialKey::new(
            tree.snapshot_tree_lifetime(),
            tree.node(root).unwrap().id,
            surface,
            revision,
            metrics,
        )
        .unwrap();
        let stale = SdfMaterialKey::new(
            tree.snapshot_tree_lifetime(),
            tree.node(root).unwrap().id,
            surface,
            revision.checked_increment().unwrap(),
            metrics,
        )
        .unwrap();
        renderer.register_image_rgba8_srgb(1, 1, 1, &[255; 4]);
        let existing = renderer.admit_image(1).unwrap();
        gpu.pending_unregistrations
            .lock()
            .unwrap()
            .push(PendingImageUnregistration {
                texture_id: 2,
                retained_textures: Vec::new(),
            });
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("reservation queued collision"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        gpu.pending_registrations
            .lock()
            .unwrap()
            .push(PendingImageRegistration {
                texture_id: 3,
                view: texture.create_view(&Default::default()),
                nearest: true,
            });
        let ordinary = gpu.queue_image_rgba8_srgb(4, 1, 1, vec![255; 4]).unwrap();
        let reservation = renderer.reserve_sdf_texture(key.clone()).unwrap();
        assert_eq!(reservation.texture_id(), 5);
        let independent = renderer.reserve_sdf_texture(key.clone()).unwrap();
        assert_eq!(independent.texture_id(), 6);
        renderer.drain_pending_image_registrations();
        assert!(ordinary.try_resolve().unwrap().is_some());
        assert_eq!(existing.availability(), Ok(()));

        let mut producer = Some(
            CustomRenderPass::new_unpublished(
                reservation.texture_id(),
                gpu.clone(),
                PhysicalRect::new(0, 0, 120, 30),
            )
            .unwrap(),
        );
        let mut frame = producer
            .as_ref()
            .unwrap()
            .begin_frame(Some("reserved front"))
            .unwrap();
        {
            let (encoder, view) = frame.encoder_and_view();
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("prepare authenticated front"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }
        producer
            .as_mut()
            .unwrap()
            .submit_and_swap_deferred_registration(frame)
            .unwrap();
        assert!(matches!(
            renderer.register_reserved_sdf_front(&reservation, &stale, &key, &mut producer),
            Err(SdfReservationError::KeyMismatch)
        ));
        assert!(producer.is_some());
        assert!(matches!(
            renderer.admit_image(5),
            Err(ImageAdmissionError::MissingRegistration(5))
        ));
        let receipt = renderer
            .register_reserved_sdf_front(&reservation, &key, &key, &mut producer)
            .unwrap();
        assert!(producer.is_none());
        let binding = receipt.binding().clone();
        assert_eq!(
            renderer.admit_image(5).unwrap().identity(),
            binding.identity()
        );
        assert_eq!(binding.availability(), Ok(()));
        assert!(matches!(
            renderer.register_reserved_sdf_front(&reservation, &key, &key, &mut producer),
            Err(SdfReservationError::AlreadyRegistered)
        ));

        gpu.pending_unregistrations
            .lock()
            .unwrap()
            .push(PendingImageUnregistration {
                texture_id: 5,
                retained_textures: Vec::new(),
            });
        assert!(
            catch_unwind(AssertUnwindSafe(
                || renderer.drain_pending_image_registrations()
            ))
            .is_err()
        );
        assert_eq!(binding.availability(), Ok(()));
        assert_eq!(
            renderer.admit_image(5).unwrap().identity(),
            binding.identity()
        );
        gpu.pending_unregistrations.lock().unwrap().clear();

        let generation = match receipt.into_material_record(&stale) {
            Err((_, generation)) => generation,
            Ok(_) => panic!("stale receipt admitted"),
        };
        // Even direct P3 recovery cannot relabel a reserved generation under a new K.
        let generation = match SdfMaterialProducerRecord::from_admitted_generation(
            &stale,
            stale.clone(),
            generation,
        ) {
            Err((_, generation)) => generation,
            Ok(_) => panic!("reserved front relabeled"),
        };
        let mut record = match SdfMaterialProducerRecord::from_admitted_generation(
            &key,
            key.clone(),
            generation,
        ) {
            Ok(record) => record,
            Err(_) => panic!("authenticated current receipt rejected"),
        };
        assert!(
            matches!(record.publication().status(), SdfMaterialStatus::Ready { binding: current }
            if current.identity() == binding.identity())
        );
        let usage = record.acquire().unwrap();
        let mut scene = SceneBuilder::new();
        scene.push_admitted_image(
            rect,
            usage.binding(),
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            0,
            None,
        );
        let scene = scene.build();
        assert!(!record.retire_if_ready(&mut renderer).unwrap());
        assert!(renderer.protected_sdf_texture_ids.contains(&5));
        assert_eq!(binding.availability(), Ok(()));
        drop(scene);
        drop(usage);
        assert!(record.retire_if_ready(&mut renderer).unwrap());
        assert_eq!(
            binding.availability(),
            Err(ImageBindingFailure::Unregistered)
        );
        assert!(!renderer.protected_sdf_texture_ids.contains(&5));
        assert!(!renderer.sdf_texture_reservations.contains_key(&5));
        assert_eq!(existing.availability(), Ok(()));

        renderer.next_sdf_texture_id = Some(u64::MAX);
        let last = renderer.reserve_sdf_texture(key.clone()).unwrap();
        assert_eq!(last.texture_id(), u64::MAX);
        assert!(matches!(
            renderer.reserve_sdf_texture(key),
            Err(SdfReservationError::Exhausted)
        ));
    }
}
