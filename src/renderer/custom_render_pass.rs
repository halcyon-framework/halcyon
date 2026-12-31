//! Offscreen rendering and ordinary Image publication (SPEC-HAL-295A).
//!
//! Widgets use [`CustomRenderAdmission`] to opt into
//! [per-target preparation](super::custom_render_prepare). The engine
//! supplies the final target metrics and resolves the reported
//! [`CustomRenderPresentationBinding`] for ordinary Image composition.
//!
//! [`CustomRenderPass`] owns a front and back texture. Use a
//! [`CustomRenderFrame`] to record into the back texture, then submit and swap
//! to queue the front for registration. [`CustomRenderLifecycle`] covers
//! registration, resizing and explicit cleanup.

use crate::renderer::wgpu_renderer::{GpuResources, HdrFinalCustody, PendingImageRegistration, PendingImageUnregistration, WgpuRenderer};
use std::{
    num::NonZeroU64,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

pub use crate::renderer::pixel_coverage::PhysicalRect;

#[cfg(test)]
pub(crate) mod audit {
    use std::cell::{Cell, RefCell};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum CustomRenderAuditEvent {
        Submission,
        Registration,
        Unregistration,
    }

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) struct CustomRenderAuditSnapshot {
        pub custom_render_passes:         u64,
        pub custom_textures:              u64,
        pub custom_command_encoders:      u64,
        pub custom_submissions:           u64,
        pub custom_registrations:         u64,
        pub custom_unregistrations:       u64,
        pub device_lifetime_observations: u64,
        pub device_lost_callbacks:        u64,
        pub plot_renderers:               u64,
        pub worker_pools:                 u64,
        pub workers:                      u64,
    }

    impl CustomRenderAuditSnapshot {
        const ZERO: Self = Self {
            custom_render_passes:         0,
            custom_textures:              0,
            custom_command_encoders:      0,
            custom_submissions:           0,
            custom_registrations:         0,
            custom_unregistrations:       0,
            device_lifetime_observations: 0,
            device_lost_callbacks:        0,
            plot_renderers:               0,
            worker_pools:                 0,
            workers:                      0,
        };
    }

    thread_local! {
        static SNAPSHOT: Cell<CustomRenderAuditSnapshot> = const {
            Cell::new(CustomRenderAuditSnapshot::ZERO)
        };
        static EVENTS: RefCell<Vec<CustomRenderAuditEvent>> = const { RefCell::new(Vec::new()) };
    }

    fn update(f: impl FnOnce(&mut CustomRenderAuditSnapshot)) {
        SNAPSHOT.with(|snapshot| {
            let mut next = snapshot.get();
            f(&mut next);
            snapshot.set(next);
        });
    }

    pub(crate) fn snapshot() -> CustomRenderAuditSnapshot {
        SNAPSHOT.get()
    }

    pub(crate) fn events() -> Vec<CustomRenderAuditEvent> {
        EVENTS.with(|events| events.borrow().clone())
    }

    pub(crate) fn record_custom_render_pass() {
        update(|snapshot| snapshot.custom_render_passes += 1);
    }

    pub(crate) fn record_custom_texture() {
        update(|snapshot| snapshot.custom_textures += 1);
    }

    pub(crate) fn record_command_encoder() {
        update(|snapshot| snapshot.custom_command_encoders += 1);
    }

    pub(crate) fn record_submission() {
        update(|snapshot| snapshot.custom_submissions += 1);
        EVENTS.with(|events| events.borrow_mut().push(CustomRenderAuditEvent::Submission));
    }

    pub(crate) fn record_registration() {
        update(|snapshot| snapshot.custom_registrations += 1);
        EVENTS.with(|events| events.borrow_mut().push(CustomRenderAuditEvent::Registration));
    }

    pub(crate) fn record_unregistration() {
        update(|snapshot| snapshot.custom_unregistrations += 1);
        EVENTS.with(|events| events.borrow_mut().push(CustomRenderAuditEvent::Unregistration));
    }

    pub(crate) fn record_device_lifetime_observation() {
        update(|snapshot| snapshot.device_lifetime_observations += 1);
    }

    pub(crate) fn record_device_lost_callback() {
        update(|snapshot| snapshot.device_lost_callbacks += 1);
    }

    pub(crate) fn record_plot_renderer() {
        update(|snapshot| snapshot.plot_renderers += 1);
    }

    pub(crate) fn record_worker_pool(workers: usize) {
        update(|snapshot| {
            snapshot.worker_pools += 1;
            snapshot.workers += workers as u64;
        });
    }
}

/// Failures reported by the offscreen custom-render lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomRenderPassError {
    /// The requested texture has zero width or zero height.
    ZeroSizedTexture {
        /// Requested width in physical pixels.
        width: u32,

        /// Requested height in physical pixels.
        height: u32,
    },

    /// The producer is destroyed, a required texture is absent, or the
    /// renderer device association is invalid.
    Destroyed,

    /// A live content lease prevents the requested reuse of producer backing.
    ContentPinned,

    /// The GPU queue returned no submission on a non-`wasm32` target.
    SubmissionRejected,
}

impl std::fmt::Display for CustomRenderPassError {
    /// Formats the failure, including the requested dimensions for a zero-sized texture.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroSizedTexture { width, height } => write!(f, "custom render pass texture size must be non-zero, got {}x{}", width, height),
            Self::Destroyed => write!(f, "custom render pass has been destroyed"),
            Self::ContentPinned => write!(f, "custom render back texture has a live content lease"),
            Self::SubmissionRejected => write!(f, "custom render submission was rejected by the GPU queue"),
        }
    }
}

impl std::error::Error for CustomRenderPassError {}

/// Result of a custom-render lifecycle operation.
pub type CustomRenderPassResult<T> = Result<T, CustomRenderPassError>;

static NEXT_CUSTOM_RENDER_PRESENTATION_ID: AtomicU64 = AtomicU64::new(1);

/// Opaque identity shared by a custom-render admission marker and its
/// presentation bindings.
///
/// The engine pairs this identity with its current target surface to resolve
/// the participant's published front (SPEC-HAL-295A).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CustomRenderPresentationId(NonZeroU64);

/// Presentation identity and texture ID reported during target preparation.
///
/// The engine supplies the target surface separately and evaluates the
/// reported binding for publication (SPEC-HAL-266A).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomRenderPresentationBinding {
    presentation_id:        CustomRenderPresentationId,
    texture_id:             u64,
    canonical_over_neutral: bool,
}

impl CustomRenderPresentationBinding {
    /// Returns the stored presentation identity.
    pub const fn presentation_id(self) -> CustomRenderPresentationId {
        self.presentation_id
    }

    /// Returns the stored texture ID.
    pub const fn texture_id(self) -> u64 {
        self.texture_id
    }

    pub(crate) const fn canonical_over_neutral(self) -> bool {
        self.canonical_over_neutral
    }
}

/// Widget-held marker for explicit custom-render opt-in (SPEC-HAL-295A).
///
/// A participating widget stores this marker in addition to implementing
/// `CustomRenderParticipant`. The engine owns participant registration and
/// target preparation.
#[derive(Debug)]
#[must_use = "store this marker on the admitted custom-render widget"]
pub struct CustomRenderAdmission {
    presentation_id: CustomRenderPresentationId,
}

impl CustomRenderAdmission {
    /// Creates an opt-in marker with a fresh presentation identity.
    ///
    /// The `GpuResources` argument places opt-in at the public resource
    /// boundary. Construction uses only the presentation identity allocator,
    /// and the marker stores only that identity. Resource admission stays
    /// with the engine's existing checks.
    ///
    /// # Panics
    ///
    /// Panics if the presentation identity space is exhausted.
    pub fn from_gpu_resources(_gpu: &GpuResources) -> Self {
        Self::new()
    }

    /// Copies this marker's presentation identity.
    pub const fn presentation_id(&self) -> CustomRenderPresentationId {
        self.presentation_id
    }

    /// Pairs the marker's identity with the supplied texture ID for reporting
    /// in a target preparation outcome.
    pub const fn presentation_binding(&self, texture_id: u64) -> CustomRenderPresentationBinding {
        CustomRenderPresentationBinding {
            presentation_id: self.presentation_id,
            texture_id,
            canonical_over_neutral: false,
        }
    }

    pub(crate) fn loading_presence_binding(&self, texture_id: u64, terminal: bool) -> CustomRenderPresentationBinding {
        CustomRenderPresentationBinding {
            presentation_id: self.presentation_id,
            texture_id,
            canonical_over_neutral: terminal,
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        Self::new()
    }

    fn new() -> Self {
        let value = match NEXT_CUSTOM_RENDER_PRESENTATION_ID.try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1)) {
            Ok(value) => value,
            Err(_) => panic!("custom-render presentation identity space exhausted"),
        };
        let Some(value) = NonZeroU64::new(value) else {
            unreachable!("custom-render presentation identities start at one")
        };
        Self {
            presentation_id: CustomRenderPresentationId(value),
        }
    }
}

/// Offscreen producer operations for ordinary Image sampling (SPEC-HAL-295
/// and SPEC-HAL-295A).
///
/// Every registered or published front must already sample as
/// premultiplied-linear RGBA (SPEC-HAL-263A). Filtering selects how to sample
/// that content. The caller explicitly destroys the producer through this
/// lifecycle.
pub trait CustomRenderLifecycle {
    /// Returns the image registration ID for this producer.
    fn texture_id(&self) -> u64;

    /// Returns the stored physical rectangle, including its origin.
    fn physical_rect(&self) -> PhysicalRect;

    /// Queues the current front view for registration by the renderer.
    fn queue_front_registration(&self) -> CustomRenderPassResult<()>;

    /// Clears pending registrations for this producer and registers the
    /// current front with the supplied renderer.
    fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()>;

    /// Creates an encoder and view for recording into the current back texture.
    /// A live lease on that content can refuse the operation.
    fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame>;

    /// Submits the frame before swapping textures and queuing registration of
    /// the new front.
    fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()>;

    /// Queues removal of the old front, recreates the texture pair, and
    /// queues registration of the new front.
    fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()>;

    /// Recreates the texture pair and registers the new front with the supplied renderer.
    fn resize_registered(&mut self, renderer: &mut WgpuRenderer, rect: PhysicalRect) -> CustomRenderPassResult<()>;

    /// Consumes the producer, unregisters it from the renderer, and releases its textures.
    fn destroy(self, renderer: &mut WgpuRenderer)
    where
        Self: Sized;

    /// Consumes the producer and queues unregistration, retaining its
    /// textures in the queued operation.
    fn destroy_deferred(self) -> CustomRenderPassResult<()>
    where
        Self: Sized;
}

/// Offscreen producer with a front texture for Image sampling and a back
/// texture for recording (SPEC-HAL-295 and SPEC-HAL-295A).
///
/// Record into the back texture, then submit and swap to queue the new
/// front for registration. Published fronts must already sample as
/// premultiplied-linear RGBA (SPEC-HAL-263A).
///
/// Use [`Self::destroy`] or [`Self::destroy_deferred`] for explicit cleanup.
/// In debug builds, dropping the producer checks that it was destroyed.
#[must_use = "call destroy(renderer) before dropping a CustomRenderPass"]
pub struct CustomRenderPass {
    texture_id:             u64,
    gpu:                    GpuResources,
    rect:                   PhysicalRect,
    nearest:                bool,
    final_format:           wgpu::TextureFormat,
    hdr_custody:            Option<Arc<HdrFinalCustody>>,
    front_texture:          Option<wgpu::Texture>,
    back_texture:           Option<wgpu::Texture>,
    // Lazy HAL381 content guards. Ordinary custom/3D callers allocate none.
    front_content:          Option<Arc<HdrContentView>>,
    back_content:           Option<Arc<HdrContentView>>,
    swap_count:             u64,
    destroyed:              bool,
    unadmitted_preparation: Option<Arc<UnadmittedPreparation>>,
}

struct HdrContentView {
    view: wgpu::TextureView,
}

/// Real retained bytes plus write exclusion; registration evidence alone owns
/// neither. Kept private to the existing offscreen resource owner.
pub(crate) struct HdrFrontReadLease {
    content: Arc<HdrContentView>,
    texture: wgpu::Texture,
    custody: Arc<HdrFinalCustody>,
    queue:   std::sync::Weak<wgpu::Queue>,
    wake:    crate::renderer::image_binding::ImageAdmissionMailbox,
}

impl Drop for HdrFrontReadLease {
    fn drop(&mut self) {
        let retained = (self.content.clone(), self.texture.clone(), self.custody.clone());
        let wake = self.wake.clone();
        // The last CPU reader ends only after its submitted reads are ordered.
        // Retain the write exclusion through actual same-Queue completion.
        if let Some(queue) = self.queue.upgrade() {
            crate::renderer::on_submitted_work_done(&queue, move || {
                drop(retained);
                wake.notify();
            });
        } else {
            // No live renderer/Context Queue owner remains. Keeping an Arc to
            // that Queue inside its own retirement callback would leak both.
            drop(retained);
            wake.notify();
        }
    }
}

pub(crate) struct HdrFrontPin {
    lease:        Arc<HdrFrontReadLease>,
    registration: crate::renderer::image_binding::ImageBindingRequest,
    swap_count:   u64,
    _ui_owner:    std::marker::PhantomData<std::rc::Rc<()>>,
}

impl HdrFrontPin {
    pub(crate) fn registered(&self) -> Result<Option<crate::renderer::image_binding::ImageBinding>, crate::renderer::image_binding::ImageAdmissionError> {
        let binding = self.registration.try_resolve()?;
        if let Some(binding) = &binding {
            binding
                .availability()
                .map_err(crate::renderer::image_binding::ImageAdmissionError::Unavailable)?;
        }
        Ok(binding)
    }

    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self.lease.content.view
    }

    pub(crate) fn read_lease(&self) -> Arc<HdrFrontReadLease> {
        self.lease.clone()
    }
}

struct UnadmittedPreparation {
    queue:            Arc<wgpu::Queue>,
    last_submission:  Mutex<Option<Arc<AtomicBool>>>,
    uncertified:      AtomicBool,
    #[cfg(test)]
    observation_held: Arc<AtomicBool>,
}

#[derive(Debug)]
pub(super) enum UnadmittedPreparationError {
    NotTracked,
    Uncertified,
    PollFailed,
}

struct UnadmittedSubmission {
    work:       [Option<Arc<UnadmittedPreparation>>; 2],
    registered: bool,
}

impl UnadmittedSubmission {
    fn register(&mut self, queue: &Arc<wgpu::Queue>) {
        for (index, work) in self.work.iter().enumerate() {
            let Some(work) = work else { continue };

            // The two handoff slots may refer to the same producer record.
            if index == 1 && self.work[0].as_ref().is_some_and(|first| Arc::ptr_eq(first, work)) {
                continue;
            }

            // A queue mismatch leaves this producer uncertified.
            if !Arc::ptr_eq(&work.queue, queue) {
                work.uncertified.store(true, Ordering::Release);
            }

            let completion = Arc::new(AtomicBool::new(false));
            let mut last = work.last_submission.lock().unwrap_or_else(|error| {
                work.uncertified.store(true, Ordering::Release);
                error.into_inner()
            });
            *last = Some(completion.clone());
            // Serialize record/callback registration, so the last record covers
            // every already-enqueued submission even with concurrent producers.
            crate::renderer::on_submitted_work_done(queue, move || {
                completion.store(true, Ordering::Release);
            });
        }

        self.registered = true;
    }
}

impl Drop for UnadmittedSubmission {
    fn drop(&mut self) {
        if !self.registered {
            for work in self.work.iter().flatten() {
                work.uncertified.store(true, Ordering::Release);
            }
        }
    }
}

impl CustomRenderPass {
    /// Allocates an offscreen texture pair using nearest sampling and queues
    /// the initial front for registration.
    ///
    /// Uses [`Self::new_with_filter`] with nearest filtering selected.
    pub fn new(texture_id: u64, gpu: GpuResources, rect: PhysicalRect) -> CustomRenderPassResult<Self> {
        Self::new_with_filter(texture_id, gpu, rect, true)
    }

    pub(crate) fn new_unpublished(texture_id: u64, gpu: GpuResources, rect: PhysicalRect) -> CustomRenderPassResult<Self> {
        Self::new_with_filter_and_publication(texture_id, gpu, rect, true, false)
    }

    pub(crate) fn new_unpublished_with_filter(texture_id: u64, gpu: GpuResources, rect: PhysicalRect, nearest: bool) -> CustomRenderPassResult<Self> {
        Self::new_with_filter_and_publication(texture_id, gpu, rect, nearest, false)
    }

    /// Allocates front and back textures in the renderer's format using the
    /// physical dimensions of `rect`. The origin is stored as metadata.
    /// Queues the newly allocated front for registration.
    ///
    /// `nearest` selects nearest or linear sampling. The caller supplies
    /// premultiplied-linear contents for published fronts.
    ///
    /// # Errors
    ///
    /// Rejects zero-sized textures and invalid renderer device associations.
    pub fn new_with_filter(texture_id: u64, gpu: GpuResources, rect: PhysicalRect, nearest: bool) -> CustomRenderPassResult<Self> {
        Self::new_with_filter_and_publication(texture_id, gpu, rect, nearest, true)
    }

    fn new_with_filter_and_publication(
        texture_id: u64,
        gpu: GpuResources,
        rect: PhysicalRect,
        nearest: bool,
        publish_initial_front: bool,
    ) -> CustomRenderPassResult<Self> {
        let format = gpu.format;
        Self::new_with_format(texture_id, gpu, rect, nearest, publish_initial_front, format)
    }

    pub(crate) fn new_private_hdr_final(
        texture_id: u64,
        gpu: GpuResources,
        rect: PhysicalRect,
        charge: Box<crate::renderer::gpu_custody::GpuCharge>,
    ) -> Result<Self, &'static str> {
        if !gpu.private_hdr_owner_live() {
            return Err("renderer retired");
        }

        // Create the pair before reserving its existing HDR custody.
        let mut pass =
            Self::new_with_format(texture_id, gpu, rect, false, false, wgpu::TextureFormat::Rgba16Float).map_err(|_| "invalid private HDR final extent")?;
        let textures = [pass.front_texture.as_ref().unwrap().clone(), pass.back_texture.as_ref().unwrap().clone()];

        match pass.gpu.reserve_hdr_final_custody(texture_id, charge, textures) {
            Ok(custody) => {
                pass.hdr_custody = Some(custody);
                Ok(pass)
            }
            Err(error) => {
                pass.release_textures();
                Err(error)
            }
        }
    }

    fn new_with_format(
        texture_id: u64,
        gpu: GpuResources,
        rect: PhysicalRect,
        nearest: bool,
        publish_initial_front: bool,
        format: wgpu::TextureFormat,
    ) -> CustomRenderPassResult<Self> {
        Self::validate_rect(rect)?;

        // Check the renderer/device association before allocating textures.
        if !gpu.renderer_device_matches() {
            return Err(CustomRenderPassError::Destroyed);
        }

        let front_texture = Some(Self::create_offscreen_texture(&gpu, rect, format, "CustomRenderPass Front Texture"));
        let back_texture = Some(Self::create_offscreen_texture(&gpu, rect, format, "CustomRenderPass Back Texture"));

        // Unpublished producers retain their own submission tracking.
        let unadmitted_preparation = (!publish_initial_front).then(|| {
            Arc::new(UnadmittedPreparation {
                queue:                         gpu.queue.clone(),
                last_submission:               Mutex::new(None),
                uncertified:                   AtomicBool::new(false),
                #[cfg(test)]
                observation_held:              Arc::new(AtomicBool::new(false)),
            })
        });

        let pass = Self {
            texture_id,
            gpu,
            rect,
            nearest,
            final_format: format,
            hdr_custody: None,
            front_texture,
            back_texture,
            front_content: None,
            back_content: None,
            swap_count: 0,
            destroyed: false,
            unadmitted_preparation,
        };
        #[cfg(test)]
        audit::record_custom_render_pass();

        if publish_initial_front {
            pass.queue_front_registration()?;
        }

        Ok(pass)
    }

    /// Returns the stored Image texture ID used for registration.
    pub fn texture_id(&self) -> u64 {
        self.texture_id
    }

    /// Returns the stored physical rectangle, including its origin.
    pub fn physical_rect(&self) -> PhysicalRect {
        self.rect
    }

    /// Returns the stored `(width, height)` in physical pixels.
    pub fn physical_size(&self) -> (u32, u32) {
        self.rect.size()
    }

    /// Returns the stored output texture format.
    pub fn texture_format(&self) -> wgpu::TextureFormat {
        self.final_format
    }

    #[cfg(any(test, feature = "test-harness"))]
    pub(crate) fn front_texture_for_test(&self) -> CustomRenderPassResult<&wgpu::Texture> {
        self.front_texture.as_ref().ok_or(CustomRenderPassError::Destroyed)
    }

    /// Returns the number of frame swaps since the texture pair was created.
    /// Recreating the pair resets the count.
    pub fn swap_count(&self) -> u64 {
        self.swap_count
    }

    /// Queues registration of the current front view using the stored
    /// sampling preference. The front must already sample as
    /// premultiplied-linear RGBA.
    pub fn queue_front_registration(&self) -> CustomRenderPassResult<()> {
        let registration = self.front_registration()?;

        let mut pending = self.gpu.pending_registrations.lock().unwrap_or_else(|e| e.into_inner());
        pending.push(registration);
        #[cfg(test)]
        audit::record_registration();

        Ok(())
    }

    /// Discards pending registrations for this producer and queues removal
    /// of its Image registration. The live producer keeps its textures.
    pub fn queue_front_unregistration(&self) -> CustomRenderPassResult<()> {
        self.queue_unregistration(Vec::new())
    }

    pub(crate) fn request_plot_front_admission(&self, current: Arc<AtomicBool>) -> CustomRenderPassResult<super::image_binding::ImageBindingRequest> {
        let registration = self.front_registration()?;
        #[cfg(test)]
        audit::record_registration();
        Ok(self.gpu.image_admission.request_plot_front(registration, current))
    }

    fn queue_unregistration(&self, retained_textures: Vec<wgpu::Texture>) -> CustomRenderPassResult<()> {
        if self.destroyed {
            return Err(CustomRenderPassError::Destroyed);
        }

        // Discard queued publications before recording removal.
        self.discard_pending_registrations();
        let mut pending = self.gpu.pending_unregistrations.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(custody) = &self.hdr_custody {
            self.gpu.queue_hdr_final_removal(&mut pending, custody, retained_textures);
        } else {
            pending.push(PendingImageUnregistration {
                texture_id: self.texture_id,
                retained_textures,
            });
        }

        #[cfg(test)]
        audit::record_unregistration();

        Ok(())
    }

    /// Discards pending registrations before looking up the current front.
    /// Registers the view directly on `renderer` with the stored sampling
    /// preference. The front must already sample as premultiplied-linear RGBA.
    pub fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()> {
        self.discard_pending_registrations();
        let registration = self.front_registration()?;

        if registration.nearest {
            renderer.register_image_from_view_nearest(registration.texture_id, registration.view);
        } else {
            renderer.register_image_from_view(registration.texture_id, registration.view);
        }
        #[cfg(test)]
        audit::record_registration();

        Ok(())
    }

    /// Creates a command encoder and back-texture view for offscreen recording.
    /// The optional `label` names the encoder.
    ///
    /// # Errors
    ///
    /// Requires a live producer with a back texture. A live lease on the
    /// back content returns [`CustomRenderPassError::ContentPinned`].
    pub fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame> {
        self.ensure_live()?;
        if self.back_content.as_ref().is_some_and(|content| Arc::strong_count(content) != 1) {
            return Err(CustomRenderPassError::ContentPinned);
        }

        let back_texture = self.back_texture.as_ref().ok_or(CustomRenderPassError::Destroyed)?;
        let back_view = back_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
        #[cfg(test)]
        audit::record_command_encoder();

        Ok(CustomRenderFrame {
            encoder: Some(encoder),
            back_view,
            unadmitted_preparation: self.unadmitted_preparation.clone(),
        })
    }

    /// Submits the recorded frame to the producer's queue, then swaps the
    /// front and back textures and their content guards. Advances the swap
    /// count and queues registration of the new front.
    ///
    /// On non-`wasm32` targets, a rejected submission returns before the
    /// swap. GPU completion is separate from this submission and swap.
    pub fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()> {
        self.submit_and_swap_deferred_registration(frame)?;
        self.queue_front_registration()
    }

    pub(crate) fn submit_and_swap_deferred_registration(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()> {
        self.ensure_live()?;

        // Keep the handoff guard alive through submit and observer registration.
        let mut preparation = UnadmittedSubmission {
            work:       [self.unadmitted_preparation.clone(), frame.unadmitted_preparation.clone()],
            registered: false,
        };
        let submission = self.gpu.queue.submit(std::iter::once(frame.finish()));

        // Native rejection must not advance the front texture.
        if !cfg!(target_arch = "wasm32") && submission.is_none() {
            return Err(CustomRenderPassError::SubmissionRejected);
        }

        preparation.register(&self.gpu.queue);
        #[cfg(test)]
        audit::record_submission();

        // Swap after the submission handoff; GPU completion remains asynchronous.
        std::mem::swap(&mut self.front_texture, &mut self.back_texture);
        std::mem::swap(&mut self.front_content, &mut self.back_content);
        self.swap_count += 1;

        Ok(())
    }

    /// Recreates both textures for `rect`, even when the rectangle is
    /// unchanged. Queues unregistration with the old textures retained,
    /// resets the swap count during recreation, and queues the new front.
    pub fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        Self::validate_rect(rect)?;

        let retained_textures = self.take_textures();
        self.queue_unregistration(retained_textures)?;

        self.recreate_textures(rect);
        self.queue_front_registration()
    }

    pub(crate) fn resize_unpublished(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        Self::validate_rect(rect)?;
        let retained_textures = self.take_textures();
        self.queue_unregistration(retained_textures)?;
        self.recreate_textures(rect);
        Ok(())
    }

    /// Discards pending registrations, unregisters the old front on
    /// `renderer`, and recreates both textures for `rect`. The recreation
    /// resets the swap count. Registers the new front on that renderer.
    pub fn resize_registered(&mut self, renderer: &mut WgpuRenderer, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        Self::validate_rect(rect)?;

        self.discard_pending_registrations();
        renderer.unregister_image(self.texture_id);

        self.recreate_textures(rect);
        self.register_front_now(renderer)
    }

    /// Consumes the producer, discards pending registrations, unregisters
    /// the Image from `renderer`, and releases its textures.
    pub fn destroy(mut self, renderer: &mut WgpuRenderer) {
        self.discard_pending_registrations();
        renderer.unregister_image(self.texture_id);
        #[cfg(test)]
        audit::record_unregistration();

        self.release_textures();
    }

    /// Consumes the producer and queues unregistration with the textures
    /// retained in the queued operation.
    pub fn destroy_deferred(mut self) -> CustomRenderPassResult<()> {
        if self.destroyed {
            return Err(CustomRenderPassError::Destroyed);
        }

        let retained_textures = self.take_textures();
        self.queue_unregistration(retained_textures)?;
        self.destroyed = true;

        Ok(())
    }

    fn ensure_live(&self) -> CustomRenderPassResult<()> {
        if self.destroyed || self.hdr_custody.as_ref().is_some_and(|custody| !self.gpu.hdr_final_is_live(custody)) {
            Err(CustomRenderPassError::Destroyed)
        } else {
            Ok(())
        }
    }

    fn validate_rect(rect: PhysicalRect) -> CustomRenderPassResult<()> {
        if rect.is_empty() {
            Err(CustomRenderPassError::ZeroSizedTexture {
                width:  rect.width,
                height: rect.height,
            })
        } else {
            Ok(())
        }
    }

    fn create_offscreen_texture(gpu: &GpuResources, rect: PhysicalRect, format: wgpu::TextureFormat, label: &'static str) -> wgpu::Texture {
        #[cfg(test)]
        audit::record_custom_texture();
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width:                 rect.width,
                height:                rect.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    fn recreate_textures(&mut self, rect: PhysicalRect) {
        self.front_content = None;
        self.back_content = None;
        self.front_texture = Some(Self::create_offscreen_texture(&self.gpu, rect, self.final_format, "CustomRenderPass Front Texture"));
        self.back_texture = Some(Self::create_offscreen_texture(&self.gpu, rect, self.final_format, "CustomRenderPass Back Texture"));
        self.rect = rect;
        self.swap_count = 0;
    }

    fn release_textures(&mut self) {
        self.take_textures();
        self.destroyed = true;
    }

    fn take_textures(&mut self) -> Vec<wgpu::Texture> {
        self.front_content = None;
        self.back_content = None;

        let mut textures = Vec::with_capacity(2);

        // Retain the front allocation when present.
        if let Some(texture) = self.front_texture.take() {
            textures.push(texture);
        }

        // Retain the back allocation when present.
        if let Some(texture) = self.back_texture.take() {
            textures.push(texture);
        }

        textures
    }

    fn discard_pending_registrations(&self) {
        let mut pending = self.gpu.pending_registrations.lock().unwrap_or_else(|e| e.into_inner());
        pending.retain(|entry| entry.texture_id != self.texture_id);
    }

    pub(super) fn uses_baseline_resources(&self, gpu: &GpuResources) -> bool {
        std::sync::Arc::ptr_eq(&self.gpu.device, &gpu.device) && std::sync::Arc::ptr_eq(&self.gpu.queue, &gpu.queue)
    }

    /// Frozen submitted work may publish before completion, never before every
    /// outstanding producer frame is terminal. This performs no device poll.
    pub(super) fn submitted_preparation_ready(&self) -> Result<bool, UnadmittedPreparationError> {
        let work = self.unadmitted_preparation.as_ref().ok_or(UnadmittedPreparationError::NotTracked)?;

        // Submission evidence must still belong to this live producer and queue.
        if work.uncertified.load(Ordering::Acquire) || self.destroyed || !Arc::ptr_eq(&work.queue, &self.gpu.queue) {
            return Err(UnadmittedPreparationError::Uncertified);
        }

        // Outstanding producer frames still hold this shared record.
        if Arc::strong_count(work) != 1 {
            return Ok(false);
        }

        let last = work.last_submission.lock().map_err(|_| {
            work.uncertified.store(true, Ordering::Release);
            UnadmittedPreparationError::Uncertified
        })?;

        Ok(self.swap_count > 0 && last.is_some())
    }

    #[cfg(test)]
    pub(super) fn hold_preparation_observation_for_test(&self) -> Option<Arc<AtomicBool>> {
        let hold = &self.unadmitted_preparation.as_ref()?.observation_held;
        hold.store(true, Ordering::Release);
        Some(hold.clone())
    }

    /// The same tracked writer completion survives admission; sampling custody is independent.
    pub(super) fn unadmitted_preparation_complete(&self) -> Result<bool, UnadmittedPreparationError> {
        let work = self.unadmitted_preparation.as_ref().ok_or(UnadmittedPreparationError::NotTracked)?;

        // Uncertified or destroyed producers cannot supply completion evidence.
        if work.uncertified.load(Ordering::Acquire) || self.destroyed {
            return Err(UnadmittedPreparationError::Uncertified);
        }

        // Each outstanding frame owns a clone until submission or cancellation.
        if Arc::strong_count(work) != 1 {
            return Ok(false);
        }

        // Poll without waiting before inspecting the completion certificate.
        if self.gpu.device.poll(wgpu::PollType::Poll).is_err() {
            work.uncertified.store(true, Ordering::Release);
            return Err(UnadmittedPreparationError::PollFailed);
        }

        #[cfg(test)]
        if work.observation_held.load(Ordering::Acquire) {
            return Ok(false);
        }

        let last = work.last_submission.lock().map_err(|_| {
            work.uncertified.store(true, Ordering::Release);
            UnadmittedPreparationError::Uncertified
        })?;

        Ok(last.as_ref().is_none_or(|completion| completion.load(Ordering::Acquire)))
    }

    #[cfg(test)]
    pub(super) fn unadmitted_completion_for_test(&self) -> Option<Arc<AtomicBool>> {
        self.unadmitted_preparation.as_ref()?.last_submission.lock().ok()?.clone()
    }

    pub(super) fn front_registration(&self) -> CustomRenderPassResult<PendingImageRegistration> {
        self.ensure_live()?;
        let front_texture = self.front_texture.as_ref().ok_or(CustomRenderPassError::Destroyed)?;
        let view = self
            .front_content
            .as_ref()
            .map(|content| content.view.clone())
            .unwrap_or_else(|| front_texture.create_view(&wgpu::TextureViewDescriptor::default()));
        Ok(PendingImageRegistration {
            texture_id: self.texture_id,
            view,
            nearest: self.nearest,
        })
    }

    pub(crate) fn pin_hdr_front(&mut self) -> CustomRenderPassResult<HdrFrontPin> {
        self.ensure_live()?;

        if self.unadmitted_preparation.as_ref().is_some_and(|work| Arc::strong_count(work) != 1) {
            // An encoder already handed to a producer may still submit later.
            // Registration metadata cannot revoke that writer capability.
            return Err(CustomRenderPassError::ContentPinned);
        }

        let custody = self
            .hdr_custody
            .as_ref()
            .filter(|c| self.gpu.hdr_final_is_live(c))
            .ok_or(CustomRenderPassError::Destroyed)?
            .clone();
        let texture = self.front_texture.as_ref().ok_or(CustomRenderPassError::Destroyed)?.clone();

        // Cache the exact front view used by the retained read lease.
        if self.front_content.is_none() {
            self.front_content = Some(Arc::new(HdrContentView {
                view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            }));
        }

        // Track the back view as well so later swaps retain write exclusion.
        if self.back_content.is_none() {
            self.back_content = Some(Arc::new(HdrContentView {
                view: self
                    .back_texture
                    .as_ref()
                    .ok_or(CustomRenderPassError::Destroyed)?
                    .create_view(&wgpu::TextureViewDescriptor::default()),
            }));
        }

        let content = self.front_content.as_ref().unwrap().clone();
        let lease = Arc::new(HdrFrontReadLease {
            content,
            texture,
            custody,
            queue: Arc::downgrade(&self.gpu.queue),
            wake: self.gpu.image_admission.clone(),
        });

        // This exact cached view must actually survive renderer registration;
        // merely finding an entry with the same texture_id is not sufficient.
        self.queue_front_registration()?;
        let registration = self
            .gpu
            .image_admission
            .request_exact_view(self.texture_id, Some(lease.content.view.clone()), Some(lease.clone()));

        Ok(HdrFrontPin {
            lease,
            registration,
            swap_count: self.swap_count,
            _ui_owner: std::marker::PhantomData,
        })
    }

    pub(crate) fn hdr_back_writable(&self) -> bool {
        !self.destroyed && self.back_content.as_ref().is_none_or(|c| Arc::strong_count(c) == 1)
    }

    pub(crate) fn matches_hdr_pin(&self, pin: &HdrFrontPin) -> bool {
        !self.destroyed
            && self.swap_count == pin.swap_count
            && self.front_content.as_ref().is_some_and(|c| Arc::ptr_eq(c, &pin.lease.content))
            && self.hdr_custody.as_ref().is_some_and(|c| Arc::ptr_eq(c, &pin.lease.custody))
            && self.gpu.hdr_final_is_live(&pin.lease.custody)
    }
}

impl CustomRenderLifecycle for CustomRenderPass {
    fn texture_id(&self) -> u64 {
        self.texture_id()
    }

    fn physical_rect(&self) -> PhysicalRect {
        self.physical_rect()
    }

    fn queue_front_registration(&self) -> CustomRenderPassResult<()> {
        self.queue_front_registration()
    }

    fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()> {
        self.register_front_now(renderer)
    }

    fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame> {
        self.begin_frame(label)
    }

    fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()> {
        self.submit_and_swap(frame)
    }

    fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.resize(rect)
    }

    fn resize_registered(&mut self, renderer: &mut WgpuRenderer, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.resize_registered(renderer, rect)
    }

    fn destroy(self, renderer: &mut WgpuRenderer) {
        self.destroy(renderer);
    }

    fn destroy_deferred(self) -> CustomRenderPassResult<()> {
        self.destroy_deferred()
    }
}

impl Drop for CustomRenderPass {
    fn drop(&mut self) {
        debug_assert!(self.destroyed, "INV-295-6: CustomRenderPass must be destroyed before widget-owned textures are dropped");
    }
}

/// Offscreen recording frame containing a command encoder and the back
/// texture view acquired by [`CustomRenderPass::begin_frame`].
pub struct CustomRenderFrame {
    encoder:                Option<wgpu::CommandEncoder>,
    back_view:              wgpu::TextureView,
    unadmitted_preparation: Option<Arc<UnadmittedPreparation>>,
}

impl CustomRenderFrame {
    /// Borrows the frame encoder mutably and the back-texture view for
    /// recording offscreen commands.
    pub fn encoder_and_view(&mut self) -> (&mut wgpu::CommandEncoder, &wgpu::TextureView) {
        let encoder = self.encoder.as_mut().expect("CustomRenderFrame encoder already finished");
        (encoder, &self.back_view)
    }

    fn finish(mut self) -> wgpu::CommandBuffer {
        self.encoder.take().expect("CustomRenderFrame encoder already finished").finish()
    }
}

#[cfg(test)]
mod replacement_writer_tests {
    use super::*;

    #[test]
    fn sdf_replacement_uncertified_writer_cannot_publish_or_complete() {
        let renderer = pollster::block_on(WgpuRenderer::new_headless()).unwrap();
        let producer = CustomRenderPass::new_unpublished(4_202_610_901, renderer.gpu_resources(), PhysicalRect::new(0, 0, 16, 16)).unwrap();
        let frame = producer.begin_frame(Some("uncertified writer handoff")).unwrap();
        // This is the same guard used across Queue::submit and certificate
        // installation. Its nonterminal drop cannot claim no-submit cancellation.
        let handoff = UnadmittedSubmission {
            work:       [producer.unadmitted_preparation.clone(), frame.unadmitted_preparation.clone()],
            registered: false,
        };
        drop(handoff);
        assert!(matches!(producer.submitted_preparation_ready(), Err(UnadmittedPreparationError::Uncertified)));
        drop(frame);
        assert!(matches!(producer.unadmitted_preparation_complete(), Err(UnadmittedPreparationError::Uncertified)));
        assert!(!producer.destroyed);
        // There is deliberately no completion certificate for uncertain work.
        // Preserve the actual owner/resources rather than invent safe destruction.
        std::mem::forget(producer);
    }
}
