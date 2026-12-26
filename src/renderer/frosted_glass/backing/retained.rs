//! HAL385 §14 retained content, within the existing pool and original-command custody.
use super::*;
use crate::renderer::frosted_glass::prefix::{PrefixAction, PrefixWitness};

const TERMINAL_BYTES: u64 = std::mem::size_of::<FrostedGlassParams>() as u64;

#[derive(Clone)]
pub(super) struct PrefixTerminal {
    pub pipelines: Arc<FrostedPipelines>,
    pub uniform:   wgpu::Buffer,
    pub group:     wgpu::BindGroup,
    qualification: Arc<AtomicU8>,
}

pub(super) struct RetainedPrefix {
    surface:       SurfaceId,
    witness:       Option<Arc<PrefixWitness>>,
    texture:       wgpu::Texture,
    view:          wgpu::TextureView,
    terminal:      Option<PrefixTerminal>,
    bytes:         u64,
    qualification: Arc<AtomicU8>,
    producer:      Arc<AtomicU8>,
    readers:       Vec<Arc<AtomicU8>>,
}

pub(super) struct PreparedPrefix {
    pub texture:  wgpu::Texture,
    pub view:     wgpu::TextureView,
    pub terminal: Option<PrefixTerminal>,
    pub state:    Arc<AtomicU8>,
}

fn terminal(state: &Arc<AtomicU8>) -> bool {
    matches!(state.load(Ordering::Acquire), FREE | COMPLETE | CANCELLED)
}

impl RetainedPrefix {
    // Reclamation requires settled allocation scopes and terminal producer and reader states.
    fn reclaimable(&self) -> bool {
        self.qualification.load(Ordering::Acquire) != SCOPE_PENDING
            && self
                .terminal
                .as_ref()
                .is_none_or(|binding| binding.qualification.load(Ordering::Acquire) != SCOPE_PENDING)
            && terminal(&self.producer)
            && self.readers.iter().all(terminal)
    }
}

fn qualify_optional<T>(device: &wgpu::Device, allocate: impl FnOnce() -> T) -> (T, Arc<AtomicU8>) {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let resource = allocate();
    let memory = memory.pop();
    let validation = validation.pop();

    // Mark the resource ready only when both optional allocation scopes complete cleanly.
    let qualification = Arc::new(AtomicU8::new(SCOPE_PENDING));
    let result = qualification.clone();
    let settle = async move {
        let memory = memory.await;
        let validation = validation.await;
        result.store(if memory.is_none() && validation.is_none() { SCOPE_READY } else { SCOPE_OOM }, Ordering::Release);
    };

    #[cfg(not(target_arch = "wasm32"))]
    pollster::block_on(settle);
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(settle);

    (resource, qualification)
}

impl FrostPool {
    // Maintain prefixes using the existing observation, even after it reports a failure.
    pub fn maintain_observed_device(&mut self) -> bool {
        if self.device_lifetime.is_none() {
            return false;
        }

        self.maintain_prefixes();
        true
    }

    pub fn observe_device(&mut self, lifetime: crate::renderer::wgpu_renderer::DeviceLifetimeObservation) {
        self.device_lifetime.get_or_insert(lifetime);
        self.maintain_prefixes();
    }

    pub(super) fn healthy(&self) -> bool {
        self.device_lifetime.as_ref().is_some_and(|lifetime| lifetime.failure().is_none())
    }

    pub(super) fn prefix_resident_bytes(&self) -> u64 {
        self.retained.iter().map(|p| p.bytes).sum()
    }

    pub(super) fn maintain_prefixes(&mut self) {
        let healthy = self.healthy();
        if !healthy {
            self.observations.clear();
        }

        for p in &mut self.retained {
            let producer = p.producer.load(Ordering::Acquire);
            if p.terminal
                .as_ref()
                .is_some_and(|binding| binding.qualification.load(Ordering::Acquire) == SCOPE_OOM)
            {
                p.terminal = None;
                p.bytes -= TERMINAL_BYTES;
            }

            if p.qualification.load(Ordering::Acquire) == SCOPE_OOM
                && let Some(witness) = &p.witness
            {
                self.unavailable_prefix.insert(p.surface, witness.clone());
            }

            if !healthy
                || p.qualification.load(Ordering::Acquire) == SCOPE_OOM
                || matches!(producer, CANCELLED | UNCONFIRMED | SUBMISSION_UNCERTAIN)
                || p.readers
                    .iter()
                    .any(|r| matches!(r.load(Ordering::Acquire), UNCONFIRMED | SUBMISSION_UNCERTAIN))
            {
                p.witness = None;
            }

            p.readers.retain(|r| !terminal(r));
        }

        // Withdrawn witnesses keep their storage until the associated uses and scopes settle.
        self.retained.retain(|p| p.witness.is_some() || !p.reclaimable());
    }

    pub(super) fn cancel_prefix_preparation(&mut self) {
        for p in self.prepared_prefix.values() {
            let _ = p.state.compare_exchange(PREPARED, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        }
        self.prepared_prefix.clear();
        self.current_observations.clear();
    }

    pub fn cancel_selected_prefix(&mut self, surface: SurfaceId) {
        if let Some(p) = self.prepared_prefix.remove(&surface) {
            let _ = p.state.compare_exchange(PREPARED, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        }

        if let Some((_, ordinary)) = self.current_observations.get_mut(&surface) {
            *ordinary = true;
        }
        self.maintain_prefixes();
    }

    pub fn retire_prefix(&mut self, surface: SurfaceId) {
        self.cancel_selected_prefix(surface);
        self.observations.remove(&surface);
        self.current_observations.remove(&surface);
        self.unavailable_prefix.remove(&surface);

        for p in &mut self.retained {
            if p.surface == surface {
                p.witness = None;
            }
        }
        self.maintain_prefixes();
    }

    pub fn invalidate_prefix_image(&mut self, id: u64) {
        let surfaces: Vec<_> = self
            .observations
            .iter()
            .filter(|(_, (w, _))| w.images.iter().any(|(i, _)| *i == id))
            .map(|(&surface, _)| surface)
            .chain(
                self.retained
                    .iter()
                    .filter(|p| p.witness.as_ref().is_some_and(|w| w.images.iter().any(|(i, _)| *i == id)))
                    .map(|p| p.surface),
            )
            .collect();

        for surface in surfaces {
            self.retire_prefix(surface);
        }
    }

    // Select from the final admitted schedule. Activation claims the use later.
    pub fn select_prefix(&mut self, surface: SurfaceId, witness: Option<Arc<PrefixWitness>>) -> Option<PrefixAction> {
        self.maintain_prefixes();

        let Some(witness) = witness.filter(|_| self.healthy()) else {
            self.retire_prefix(surface);
            return None;
        };

        for p in &mut self.retained {
            if p.surface == surface && p.witness.as_ref().is_some_and(|w| **w != *witness) {
                p.witness = None;
            }
        }

        self.current_observations.insert(surface, (witness.clone(), true));
        if self.unavailable_prefix.get(&surface).is_some_and(|w| **w != *witness) {
            self.unavailable_prefix.remove(&surface);
        }

        let p = self.retained.iter().find(|p| p.surface == surface && p.witness.as_ref() == Some(&witness))?;
        if p.qualification.load(Ordering::Acquire) != SCOPE_READY {
            return None;
        }

        match p.producer.load(Ordering::Acquire) {
            FREE => Some(PrefixAction::Capture(witness.cutoff)),
            COMPLETE => Some(PrefixAction::Restore(witness.cutoff)),
            _ => None,
        }
    }

    // Claim a lease after plan and resident admission.
    pub fn activate_prefix(&mut self, surface: SurfaceId, action: PrefixAction) -> bool {
        if !self.healthy() {
            return false;
        }

        let Some((witness, _)) = self.current_observations.get(&surface) else {
            return false;
        };

        let Some(p) = self.retained.iter_mut().find(|p| p.surface == surface && p.witness.as_ref() == Some(witness)) else {
            return false;
        };

        if p.qualification.load(Ordering::Acquire) != SCOPE_READY || action.cutoff() != witness.cutoff {
            return false;
        }

        // Capture claims the producer. Restore creates a separate reader for the completed producer.
        let state = match p.producer.load(Ordering::Acquire) {
            FREE if matches!(action, PrefixAction::Capture(_)) => {
                p.producer.store(PREPARED, Ordering::Release);
                p.producer.clone()
            }
            COMPLETE if matches!(action, PrefixAction::Restore(_)) => {
                let reader = Arc::new(AtomicU8::new(PREPARED));
                p.readers.push(reader.clone());
                self.current_observations.get_mut(&surface).unwrap().1 = false;
                reader
            }
            _ => return false,
        };

        self.prepared_prefix.insert(
            surface,
            PreparedPrefix {
                texture: p.texture.clone(),
                view: p.view.clone(),
                state,
                terminal: p
                    .terminal
                    .as_ref()
                    .filter(|binding| binding.qualification.load(Ordering::Acquire) == SCOPE_READY)
                    .cloned(),
            },
        );

        true
    }

    fn observed_prefix(&self, surface: SurfaceId) -> Option<&RetainedPrefix> {
        let (witness, _) = self.current_observations.get(&surface)?;
        self.retained.iter().find(|p| p.surface == surface && p.witness.as_ref() == Some(witness))
    }

    pub fn prefix_charge(&self, surface: SurfaceId) -> u64 {
        self.observed_prefix(surface).map_or(0, |p| p.bytes)
    }

    pub fn prefix_can_seed(&self, surface: SurfaceId, size: (u32, u32), format: wgpu::TextureFormat) -> bool {
        self.observed_prefix(surface).is_some_and(|p| {
            p.producer.load(Ordering::Acquire) == COMPLETE
                && p.qualification.load(Ordering::Acquire) == SCOPE_READY
                && (p.texture.width(), p.texture.height()) == size
                && p.texture.format() == format
                && p.texture.sample_count() == 1
                && p.terminal
                    .as_ref()
                    .is_some_and(|binding| binding.qualification.load(Ordering::Acquire) == SCOPE_READY)
        })
    }
    #[cfg(test)]
    pub(crate) fn prefix_reader_states(&self, surface: SurfaceId) -> [usize; 8] {
        let mut counts = [0; 8];
        for prefix in self.retained.iter().filter(|prefix| prefix.surface == surface) {
            for reader in &prefix.readers {
                counts[reader.load(Ordering::Acquire) as usize] += 1;
            }
        }
        counts
    }
    #[cfg(test)]
    pub(crate) fn withhold_prefix_terminal(&mut self, surface: SurfaceId) {
        let prefix = self
            .retained
            .iter_mut()
            .find(|prefix| prefix.surface == surface && prefix.witness.is_some())
            .unwrap();
        assert!(prefix.reclaimable());
        assert!(prefix.terminal.take().is_some());
        prefix.bytes -= TERMINAL_BYTES;
    }
    pub fn prefix_resident_floor(&mut self, selected: &[SurfaceId]) -> u64 {
        self.maintain();

        // Count non-free backing and prefixes that are unreclaimable or selected with a witness.
        let backing = resident_charge(self.entries.iter().filter(|p| p.state.load(Ordering::Acquire) != FREE));
        self.retained
            .iter()
            .filter(|p| !p.reclaimable() || (p.witness.is_some() && selected.contains(&p.surface)))
            .map(|p| p.bytes)
            .try_fold(backing, u64::checked_add)
            .unwrap_or(u64::MAX)
    }

    pub fn decline_prefix(&mut self, surface: SurfaceId) {
        self.cancel_selected_prefix(surface);

        for p in &mut self.retained {
            if p.surface == surface && p.reclaimable() {
                p.witness = None;
            }
        }
        self.maintain_prefixes();
    }

    pub fn close_prefix_selection(&mut self, live: &[SurfaceId]) {
        let missing: Vec<_> = self
            .observations
            .keys()
            .copied()
            .chain(self.retained.iter().map(|p| p.surface))
            .filter(|id| !live.contains(id))
            .collect();

        for surface in missing {
            self.retire_prefix(surface);
        }
    }

    // Count ordinary admissions after preparation qualifies, including asynchronous qualification.
    pub fn admit_prefix_observations(&mut self) {
        for (&surface, (witness, ordinary)) in &self.current_observations {
            if !ordinary {
                continue;
            }
            let next = self
                .observations
                .get(&surface)
                .filter(|(old, _)| old == witness)
                .map_or(1, |(_, n)| n.saturating_add(1).min(2));
            self.observations.insert(surface, (witness.clone(), next));
        }

        // Publication/resume may call this at most once for this preparation.
        self.current_observations.clear();
    }

    pub(super) fn evict_idle_prefixes(&mut self) {
        for p in &mut self.retained {
            if p.reclaimable() {
                p.witness = None;
            }
        }
        self.maintain_prefixes();
    }

    // Reserve optional checkpoints from the headroom left after mandatory backing.
    pub fn reserve_prefix_candidates(&mut self, device: &wgpu::Device, mut headroom: u64) {
        if !self.healthy() {
            return;
        }

        let mut candidates: Vec<_> = self
            .current_observations
            .iter()
            .filter(|(_, (_, ordinary))| *ordinary)
            .map(|(&surface, (w, _))| (surface, w.clone()))
            .collect();
        candidates.sort_by_key(|(surface, _)| surface.raw());

        for (surface, witness) in candidates {
            if self.unavailable_prefix.get(&surface) == Some(&witness)
                || self.retained.iter().any(|p| p.surface == surface && p.witness.is_some())
                || !self.observations.get(&surface).is_some_and(|(old, count)| old == &witness && *count >= 2)
            {
                continue;
            }

            let Some(texture_bytes) = u64::from(witness.size.0).checked_mul(u64::from(witness.size.1)).and_then(|n| n.checked_mul(4)) else {
                continue;
            };

            if texture_bytes > headroom {
                continue;
            }

            self.maintain();
            // Use only a pipeline whose own allocation already qualified. The
            // binding belongs to this exact retained texture for its lifetime.
            let terminal_bytes = texture_bytes.checked_add(TERMINAL_BYTES);
            let pipelines = self
                .entries
                .iter()
                .find(|entry| entry.key.format == witness.format && entry.qualification.load(Ordering::Acquire) == SCOPE_READY)
                .map(|entry| entry.pipelines.clone());

            if pipelines.is_none() && self.prepared.contains_key(&surface) {
                // A pending first allocation will qualify through ordinary Compile.
                continue;
            }

            let requested = terminal_bytes
                .filter(|&bytes| bytes <= headroom && pipelines.is_some())
                .unwrap_or(texture_bytes);

            if self.resident_bytes().checked_add(requested).is_none_or(|n| n > super::super::RESIDENT_BUDGET) {
                // FREE scratch is expendable before optional retained allocation.
                for i in (0..self.entries.len()).rev() {
                    if self.entries[i].state.load(Ordering::Acquire) == FREE {
                        self.entries.remove(i);
                        for index in self.prepared.values_mut() {
                            if *index > i {
                                *index -= 1;
                            }
                        }
                    }
                }
            }

            let available = super::super::RESIDENT_BUDGET - self.resident_bytes();
            if texture_bytes > available {
                continue;
            }

            let ((texture, view), qualification) = qualify_optional(device, || {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label:                          Some("HAL385 retained optical prefix"),
                    size:                           wgpu::Extent3d {
                        width:                 witness.size.0,
                        height:                witness.size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count:                1,
                    sample_count:                   1,
                    dimension:                      wgpu::TextureDimension::D2,
                    format:                         witness.format,
                    usage:                          wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats:                   &[],
                    texture_binding_view_dimension: None,
                });
                let view = texture.create_view(&Default::default());
                (texture, view)
            });

            // Qualify the terminal binding separately when both budgets can cover it.
            let terminal = pipelines.filter(|_| requested > texture_bytes && requested <= available).map(|pipelines| {
                let ((uniform, group), qualification) = qualify_optional(device, || {
                    // The identity shader has no material reads. Its shared layout
                    // requires this immutable, device-initialized uniform binding.
                    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                        label:              Some("HAL385 retained terminal uniform"),
                        size:               TERMINAL_BYTES,
                        usage:              wgpu::BufferUsages::UNIFORM,
                        mapped_at_creation: false,
                    });
                    let group = pipelines.group(device, &uniform, &view, &view);
                    (uniform, group)
                });
                PrefixTerminal {
                    pipelines,
                    uniform,
                    group,
                    qualification,
                }
            });

            let bytes = if terminal.is_some() { requested } else { texture_bytes };
            self.retained.push(RetainedPrefix {
                surface,
                witness: Some(witness),
                texture,
                view,
                terminal,
                bytes,
                qualification,
                producer: Arc::new(AtomicU8::new(FREE)),
                readers: Vec::new(),
            });
            self.allocations += 1;
            headroom -= bytes;
        }
    }
}
