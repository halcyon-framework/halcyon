//! HAL385 §14 retained content, within the existing pool and original-command custody.
use super::*;
use crate::renderer::frosted_glass::prefix::{PrefixAction, PrefixWitness};

pub(super) struct RetainedPrefix {
    surface: SurfaceId,
    witness: Option<Arc<PrefixWitness>>,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    bytes: u64,
    qualification: Arc<AtomicU8>,
    producer: Arc<AtomicU8>,
    readers: Vec<Arc<AtomicU8>>,
}
pub(super) struct PreparedPrefix {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub state: Arc<AtomicU8>,
}
fn terminal(state: &Arc<AtomicU8>) -> bool {
    matches!(state.load(Ordering::Acquire), FREE | COMPLETE | CANCELLED)
}
impl RetainedPrefix {
    fn reclaimable(&self) -> bool {
        self.qualification.load(Ordering::Acquire) != SCOPE_PENDING
            && terminal(&self.producer) && self.readers.iter().all(terminal)
    }
}
impl FrostPool {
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
        if !healthy { self.observations.clear(); }
        for p in &mut self.retained {
            let producer = p.producer.load(Ordering::Acquire);
            if p.qualification.load(Ordering::Acquire) == SCOPE_OOM
                && let Some(witness) = &p.witness {
                self.unavailable_prefix.insert(p.surface, witness.clone());
            }
            if !healthy || p.qualification.load(Ordering::Acquire) == SCOPE_OOM
                || matches!(producer, CANCELLED | UNCONFIRMED | SUBMISSION_UNCERTAIN)
                || p.readers.iter().any(|r| matches!(r.load(Ordering::Acquire), UNCONFIRMED | SUBMISSION_UNCERTAIN))
            { p.witness = None; }
            p.readers.retain(|r| !terminal(r));
        }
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
        if let Some((_, ordinary)) = self.current_observations.get_mut(&surface) { *ordinary = true; }
        self.maintain_prefixes();
    }
    pub fn retire_prefix(&mut self, surface: SurfaceId) {
        self.cancel_selected_prefix(surface);
        self.observations.remove(&surface);
        self.current_observations.remove(&surface);
        self.unavailable_prefix.remove(&surface);
        for p in &mut self.retained {
            if p.surface == surface { p.witness = None; }
        }
        self.maintain_prefixes();
    }
    pub fn invalidate_prefix_image(&mut self, id: u64) {
        let surfaces: Vec<_> = self.observations.iter().filter(|(_, (w, _))| w.images.iter().any(|(i, _)| *i == id))
            .map(|(&surface, _)| surface).chain(self.retained.iter().filter(|p| p.witness.as_ref()
                .is_some_and(|w| w.images.iter().any(|(i, _)| *i == id))).map(|p| p.surface)).collect();
        for surface in surfaces { self.retire_prefix(surface); }
    }
    /// Called only with the final admitted schedule. A mismatch retires before Encode.
    pub fn select_prefix(&mut self, surface: SurfaceId, witness: Option<Arc<PrefixWitness>>) -> Option<PrefixAction> {
        self.maintain_prefixes();
        let Some(witness) = witness.filter(|_| self.healthy()) else {
            self.retire_prefix(surface);
            return None;
        };
        for p in &mut self.retained {
            if p.surface == surface && p.witness.as_ref().is_some_and(|w| **w != *witness) { p.witness = None; }
        }
        self.current_observations.insert(surface, (witness.clone(), true));
        if self.unavailable_prefix.get(&surface).is_some_and(|w| **w != *witness) {
            self.unavailable_prefix.remove(&surface);
        }
        let p = self.retained.iter().find(|p| p.surface == surface && p.witness.as_ref() == Some(&witness))?;
        if p.qualification.load(Ordering::Acquire) != SCOPE_READY { return None; }
        match p.producer.load(Ordering::Acquire) {
            FREE => Some(PrefixAction::Capture(witness.cutoff)),
            COMPLETE => Some(PrefixAction::Restore(witness.cutoff)),
            _ => None,
        }
    }
    /// Freeze a lease only after complete plan/resident selection succeeds.
    pub fn activate_prefix(&mut self, surface: SurfaceId, action: PrefixAction) -> bool {
        if !self.healthy() { return false; }
        let Some((witness, _)) = self.current_observations.get(&surface) else { return false; };
        let Some(p) = self.retained.iter_mut().find(|p| p.surface == surface && p.witness.as_ref() == Some(witness)) else { return false; };
        if p.qualification.load(Ordering::Acquire) != SCOPE_READY || action.cutoff() != witness.cutoff { return false; }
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
        self.prepared_prefix.insert(surface, PreparedPrefix {
            texture: p.texture.clone(), view: p.view.clone(), state,
        });
        true
    }
    pub fn prefix_charge(&self, surface: SurfaceId) -> u64 {
        let Some((witness, _)) = self.current_observations.get(&surface) else { return 0; };
        self.retained.iter().find(|p| p.surface == surface && p.witness.as_ref() == Some(witness)).map_or(0, |p| p.bytes)
    }
    pub fn prefix_resident_floor(&mut self, selected: &[SurfaceId]) -> u64 {
        self.maintain();
        let backing = resident_charge(self.entries.iter().filter(|p| p.state.load(Ordering::Acquire) != FREE));
        self.retained.iter().filter(|p| !p.reclaimable() || (p.witness.is_some() && selected.contains(&p.surface)))
            .map(|p| p.bytes).try_fold(backing, u64::checked_add).unwrap_or(u64::MAX)
    }
    pub fn decline_prefix(&mut self, surface: SurfaceId) {
        self.cancel_selected_prefix(surface);
        for p in &mut self.retained {
            if p.surface == surface && p.reclaimable() { p.witness = None; }
        }
        self.maintain_prefixes();
    }
    pub fn close_prefix_selection(&mut self, live: &[SurfaceId]) {
        let missing: Vec<_> = self.observations.keys().copied().chain(self.retained.iter().map(|p| p.surface))
            .filter(|id| !live.contains(id)).collect();
        for surface in missing { self.retire_prefix(surface); }
    }
    /// Successful current admission, including asynchronous browser qualification.
    pub fn admit_prefix_observations(&mut self) {
        for (&surface, (witness, ordinary)) in &self.current_observations {
            if !ordinary { continue; }
            let next = self.observations.get(&surface).filter(|(old, _)| old == witness)
                .map_or(1, |(_, n)| n.saturating_add(1).min(2));
            self.observations.insert(surface, (witness.clone(), next));
        }
        // Publication/resume may call this at most once for this preparation.
        self.current_observations.clear();
    }
    pub(super) fn evict_idle_prefixes(&mut self) {
        for p in &mut self.retained {
            if p.reclaimable() { p.witness = None; }
        }
        self.maintain_prefixes();
    }
    /// Optional reservation occurs after ALL mandatory backing, never requests a frame.
    pub fn reserve_prefix_candidates(&mut self, device: &wgpu::Device, mut headroom: u64) {
        if !self.healthy() { return; }
        let mut candidates: Vec<_> = self.current_observations.iter().filter(|(_, (_, ordinary))| *ordinary)
            .map(|(&surface, (w, _))| (surface, w.clone())).collect();
        candidates.sort_by_key(|(surface, _)| surface.raw());
        for (surface, witness) in candidates {
            if self.unavailable_prefix.get(&surface) == Some(&witness)
                || self.retained.iter().any(|p| p.surface == surface && p.witness.is_some())
                || !self.observations.get(&surface).is_some_and(|(old, count)| old == &witness && *count >= 2)
            { continue; }
            let Some(bytes) = u64::from(witness.size.0).checked_mul(u64::from(witness.size.1)).and_then(|n| n.checked_mul(4)) else { continue; };
            if bytes > headroom { continue; }
            self.maintain();
            if self.resident_bytes().checked_add(bytes).is_none_or(|n| n > super::super::RESIDENT_BUDGET) {
                // FREE scratch is expendable before optional retained allocation.
                for i in (0..self.entries.len()).rev() {
                    if self.entries[i].state.load(Ordering::Acquire) == FREE {
                        self.entries.remove(i);
                        for index in self.prepared.values_mut() { if *index > i { *index -= 1; } }
                    }
                }
            }
            if self.resident_bytes().checked_add(bytes).is_none_or(|n| n > super::super::RESIDENT_BUDGET) { continue; }
            let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("HAL385 retained optical prefix"),
                size: wgpu::Extent3d { width: witness.size.0, height: witness.size.1, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: witness.format, usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let qualification = Arc::new(AtomicU8::new(SCOPE_PENDING));
            #[cfg(not(target_arch = "wasm32"))]
            qualification.store(if pollster::block_on(scope.pop()).is_some() { SCOPE_OOM } else { SCOPE_READY }, Ordering::Release);
            #[cfg(target_arch = "wasm32")]
            {
                let result = qualification.clone();
                let future = scope.pop();
                wasm_bindgen_futures::spawn_local(async move {
                    result.store(if future.await.is_some() { SCOPE_OOM } else { SCOPE_READY }, Ordering::Release);
                });
            }
            self.retained.push(RetainedPrefix {
                surface, witness: Some(witness), texture, view, bytes, qualification,
                producer: Arc::new(AtomicU8::new(FREE)), readers: Vec::new(),
            });
            self.allocations += 1;
            headroom -= bytes;
        }
    }
}
