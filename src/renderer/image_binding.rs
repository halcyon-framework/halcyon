use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};

use super::wgpu_renderer::DeviceLifetimeObservation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageBindingIdentity {
    texture_id: u64,
    generation: NonZeroU64,
}

impl ImageBindingIdentity {
    pub const fn texture_id(self) -> u64 {
        self.texture_id
    }

    pub const fn generation(self) -> NonZeroU64 {
        self.generation
    }

    pub(crate) const fn new(texture_id: u64, generation: NonZeroU64) -> Self {
        Self {
            texture_id,
            generation,
        }
    }
}

pub(crate) fn next_image_generation() -> NonZeroU64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let generation = NEXT
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
            value.checked_add(1)
        })
        .expect("Image registration generation exhausted");
    NonZeroU64::new(generation).expect("Image generation is nonzero")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageBindingSampling {
    Linear,
    Nearest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ImageBindingFailure {
    Unregistered = 1,
    Replaced = 2,
    RendererDestroyed = 3,
    DeviceLost = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageAdmissionError {
    MissingRegistration(u64),
    Unavailable(ImageBindingFailure),
    RequestCancelled,
}

impl std::fmt::Display for ImageAdmissionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Image admission failed: {self:?}")
    }
}

impl std::error::Error for ImageAdmissionError {}

/// CPU evidence for one actual renderer registration. This owns no GPU handle
/// and neither extends resource lifetime nor authorizes a replacement generation.
#[derive(Clone)]
pub struct ImageBinding {
    pub(crate) state: Arc<ImageBindingState>,
}

impl ImageBinding {
    pub fn identity(&self) -> ImageBindingIdentity {
        self.state.identity
    }

    pub fn sampling(&self) -> ImageBindingSampling {
        self.state.sampling
    }

    pub fn availability(&self) -> Result<(), ImageBindingFailure> {
        self.state.availability()
    }

    pub(crate) fn observe(&self, queue: &Arc<ImageBindingInvalidations>) {
        let mut observers = self
            .state
            .observers
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        observers.retain(|observer| observer.strong_count() != 0);
        let newly_observed = !observers
            .iter()
            .any(|observer| observer.ptr_eq(&Arc::downgrade(queue)));
        if newly_observed {
            observers.push(Arc::downgrade(queue));
        }
        if newly_observed && self.state.revoked.load(Ordering::Acquire) != 0 {
            queue.push(self.identity());
        }
    }
}

impl std::fmt::Debug for ImageBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ImageBinding")
            .field("identity", &self.identity())
            .field("sampling", &self.sampling())
            .finish()
    }
}

impl PartialEq for ImageBinding {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl Eq for ImageBinding {}

pub(crate) struct ImageBindingState {
    identity: ImageBindingIdentity,
    sampling: ImageBindingSampling,
    device: DeviceLifetimeObservation,
    revoked: AtomicU8,
    observers: Mutex<Vec<Weak<ImageBindingInvalidations>>>,
}

impl ImageBindingState {
    pub(crate) fn is_revoked(&self) -> bool {
        self.revoked.load(Ordering::Acquire) != 0
    }

    pub(crate) fn new(
        identity: ImageBindingIdentity,
        sampling: ImageBindingSampling,
        device: DeviceLifetimeObservation,
    ) -> Arc<Self> {
        let state = Arc::new(Self {
            identity,
            sampling,
            device: device.clone(),
            revoked: AtomicU8::new(0),
            observers: Mutex::new(Vec::new()),
        });
        device.observe_image_binding(&state);
        state
    }

    fn availability(&self) -> Result<(), ImageBindingFailure> {
        match self.revoked.load(Ordering::Acquire) {
            1 => Err(ImageBindingFailure::Unregistered),
            2 => Err(ImageBindingFailure::Replaced),
            3 => Err(ImageBindingFailure::RendererDestroyed),
            4 => Err(ImageBindingFailure::DeviceLost),
            _ if self.device.failure().is_some() => Err(ImageBindingFailure::DeviceLost),
            _ => Ok(()),
        }
    }

    pub(crate) fn revoke(&self, reason: ImageBindingFailure) {
        if self
            .revoked
            .compare_exchange(0, reason as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let mut observers = self
            .observers
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        observers.retain(|observer| {
            if let Some(queue) = observer.upgrade() {
                queue.push(self.identity);
                true
            } else {
                false
            }
        });
    }
}

#[derive(Default)]
pub(crate) struct ImageBindingInvalidations {
    pending: Mutex<Vec<ImageBindingIdentity>>,
    wake: Option<Box<dyn Fn() + Send + Sync>>,
}

impl ImageBindingInvalidations {
    pub(crate) fn new(wake: Option<Box<dyn Fn() + Send + Sync>>) -> Self {
        Self {
            pending: Mutex::new(Vec::new()),
            wake,
        }
    }

    fn push(&self, identity: ImageBindingIdentity) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let newly_pending = !pending.contains(&identity);
        if newly_pending {
            pending.push(identity);
        }
        drop(pending);
        if newly_pending {
            if let Some(wake) = &self.wake {
                wake();
            }
        }
    }

    pub(crate) fn take(&self) -> Vec<ImageBindingIdentity> {
        std::mem::take(
            &mut *self
                .pending
                .lock()
                .unwrap_or_else(|error| error.into_inner()),
        )
    }
}

pub struct ImageBindingRequest {
    receiver: mpsc::Receiver<Result<ImageBinding, ImageAdmissionError>>,
    result: OnceLock<Result<ImageBinding, ImageAdmissionError>>,
}

impl ImageBindingRequest {
    pub fn try_resolve(&self) -> Result<Option<ImageBinding>, ImageAdmissionError> {
        if let Some(result) = self.result.get() {
            return result.clone().map(Some);
        }
        match self.receiver.try_recv() {
            Ok(result) => {
                let _ = self.result.set(result);
                self.result
                    .get()
                    .expect("received Image admission result")
                    .clone()
                    .map(Some)
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(ImageAdmissionError::RequestCancelled),
        }
    }
}

#[derive(Clone, Default)]
pub struct ImageAdmissionMailbox {
    state: Arc<ImageAdmissionMailboxState>,
}

#[derive(Default)]
struct ImageAdmissionMailboxState {
    pending: OnceLock<PendingImageAdmissions>,
    wake: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

#[derive(Default)]
struct PendingImageAdmissions {
    items: Mutex<Vec<PendingImageAdmission>>,
    has_items: AtomicBool,
}

pub(crate) struct PendingImageAdmission {
    pub(crate) texture_id: u64,
    pub(crate) sender: mpsc::Sender<Result<ImageBinding, ImageAdmissionError>>,
}

impl ImageAdmissionMailbox {
    pub(crate) fn set_wake(&self, wake: Box<dyn Fn() + Send + Sync>) {
        assert!(
            self.state.wake.set(wake).is_ok(),
            "Image admission wake owner already configured"
        );
    }

    pub(crate) fn notify(&self) {
        if let Some(wake) = self.state.wake.get() {
            wake();
        }
    }

    pub(crate) fn has_pending(&self) -> bool {
        self.state
            .pending
            .get()
            .is_some_and(|queue| queue.has_items.load(Ordering::Acquire))
    }

    pub(crate) fn request(&self, texture_id: u64) -> ImageBindingRequest {
        let (sender, receiver) = mpsc::channel();
        let queue = self.state.pending.get_or_init(Default::default);
        let mut items = queue
            .items
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let newly_pending = items.is_empty();
        items.push(PendingImageAdmission { texture_id, sender });
        queue.has_items.store(true, Ordering::Release);
        drop(items);
        if newly_pending {
            self.notify();
        }
        ImageBindingRequest {
            receiver,
            result: OnceLock::new(),
        }
    }

    pub(crate) fn take(&self) -> Vec<PendingImageAdmission> {
        self.state
            .pending
            .get()
            .map(|queue| {
                let mut items = queue
                    .items
                    .lock()
                    .unwrap_or_else(|error| error.into_inner());
                let requests = std::mem::take(&mut *items);
                queue.has_items.store(false, Ordering::Release);
                requests
            })
            .unwrap_or_default()
    }
}
