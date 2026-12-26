//! GPU resource metadata for renderer lifetime bookkeeping (SPEC-HAL-040).
//!
//! The arena records registration, reported use and scheduled record removal
//! at caller-supplied frame epochs. Renderer resource owners hold the GPU
//! objects and manage their lifetimes.

use std::collections::HashMap;

use super::FrameEpoch;

/// Opaque identifier for a record in the arena that issued it.
///
/// Each new arena starts its ID counter at zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpuResourceId(u64);

impl GpuResourceId {
    /// Returns the stored number within the issuing arena.
    #[inline]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Category of the GPU resource described by a registry record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuResourceKind {
    /// Buffer storage for GPU data.
    Buffer,

    /// A texture allocation.
    Texture,

    /// A view of a texture's contents.
    TextureView,

    /// Sampling and filtering configuration for texture reads.
    Sampler,

    /// Resource bindings supplied to a pipeline.
    BindGroup,

    /// A configured GPU pipeline.
    Pipeline,
}

/// Copyable metadata for one registered resource, with caller-reported epochs.
#[derive(Debug, Clone, Copy)]
pub struct GpuResourceMeta {
    /// Category of the registered GPU resource.
    pub kind: GpuResourceKind,

    /// Epoch supplied when the record was registered.
    pub epoch_created: FrameEpoch,

    /// Most recently recorded usage epoch, initially the registration epoch.
    pub epoch_last_used: FrameEpoch,

    /// Removal threshold for this record. `None` leaves it unscheduled.
    /// `Some(e)` makes it eligible for collection at a supplied epoch of
    /// `e` or later.
    pub destroy_after: Option<FrameEpoch>,
}

/// Registry of [`GpuResourceMeta`] records keyed by arena-local IDs.
///
/// Registration records the resource kind and epochs. The renderer reports
/// subsequent use and supplies the current epoch when collecting scheduled
/// records. GPU object ownership and retirement follow the renderer's
/// resource lifetime rules.
pub struct GpuResourceArena {
    /// Next ID to assign (monotonically increasing).
    next_id:   u64,
    /// Metadata for all registered resources.
    resources: HashMap<GpuResourceId, GpuResourceMeta>,
}

impl GpuResourceArena {
    /// Creates an empty registry with the next ID set to zero.
    pub fn new() -> Self {
        Self {
            next_id:   0,
            resources: HashMap::new(),
        }
    }

    /// Registers resource metadata and returns the next arena-local ID.
    ///
    /// Stores `kind` and uses `epoch` for both creation and last use.
    /// The new record starts with removal unscheduled.
    pub fn register(&mut self, kind: GpuResourceKind, epoch: FrameEpoch) -> GpuResourceId {
        let id = GpuResourceId(self.next_id);
        self.next_id += 1;

        let meta = GpuResourceMeta {
            kind,
            epoch_created: epoch,
            epoch_last_used: epoch,
            destroy_after: None,
        };

        self.resources.insert(id, meta);

        id
    }

    /// Replaces the last-used epoch for a known ID.
    ///
    /// Stores the supplied value even when it is earlier than the previous
    /// one. A scheduled removal keeps its recorded threshold. Unknown IDs
    /// are ignored.
    pub fn touch(&mut self, id: GpuResourceId, epoch: FrameEpoch) {
        if let Some(meta) = self.resources.get_mut(&id) {
            meta.epoch_last_used = epoch;
        }
    }

    /// Borrows the current metadata for `id`, or returns `None` if absent.
    pub fn meta(&self, id: GpuResourceId) -> Option<&GpuResourceMeta> {
        self.resources.get(&id)
    }

    /// Schedules record removal using `epoch_last_used.next()` as the threshold.
    ///
    /// If removal is already scheduled, stores the earlier of the existing
    /// and new thresholds. Unknown IDs are ignored.
    pub fn schedule_destroy(&mut self, id: GpuResourceId) {
        if let Some(meta) = self.resources.get_mut(&id) {
            let safe_epoch = meta.epoch_last_used.next();
            meta.destroy_after = Some(match meta.destroy_after {
                None => safe_epoch,
                Some(existing) => {
                    if safe_epoch < existing {
                        safe_epoch
                    } else {
                        existing
                    }
                }
            });
        }
    }

    /// Removes metadata scheduled at or before the supplied `current_epoch`.
    ///
    /// Unscheduled records and records with later thresholds remain registered.
    pub fn collect_garbage(&mut self, current_epoch: FrameEpoch) {
        self.resources.retain(|_, meta| match meta.destroy_after {
            None => true,
            Some(e) => e > current_epoch,
        });
    }

    /// Get the number of registered resources.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.resources.len()
    }

    /// Check if the arena is empty.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }
}

impl Default for GpuResourceArena {
    /// Creates the empty arena returned by [`GpuResourceArena::new`].
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arena_new_is_empty() {
        let arena = GpuResourceArena::new();
        assert!(arena.is_empty());
        assert_eq!(arena.len(), 0);
    }

    #[test]
    fn test_register_returns_unique_ids() {
        let mut arena = GpuResourceArena::new();
        let epoch = FrameEpoch::zero();

        let id1 = arena.register(GpuResourceKind::Buffer, epoch);
        let id2 = arena.register(GpuResourceKind::Texture, epoch);
        let id3 = arena.register(GpuResourceKind::Pipeline, epoch);

        assert_ne!(id1, id2);
        assert_ne!(id2, id3);
        assert_ne!(id1, id3);

        // IDs should be sequential
        assert_eq!(id1.value(), 0);
        assert_eq!(id2.value(), 1);
        assert_eq!(id3.value(), 2);

        assert_eq!(arena.len(), 3);
    }

    #[test]
    fn test_register_stores_correct_metadata() {
        let mut arena = GpuResourceArena::new();
        let epoch = FrameEpoch(42);

        let id = arena.register(GpuResourceKind::BindGroup, epoch);
        let meta = arena.meta(id).expect("resource should exist");

        assert_eq!(meta.kind, GpuResourceKind::BindGroup);
        assert_eq!(meta.epoch_created, epoch);
        assert_eq!(meta.epoch_last_used, epoch);
    }

    #[test]
    fn test_touch_updates_last_used_epoch() {
        let mut arena = GpuResourceArena::new();
        let create_epoch = FrameEpoch(10);
        let use_epoch = FrameEpoch(50);

        let id = arena.register(GpuResourceKind::Sampler, create_epoch);

        // Touch with a later epoch
        arena.touch(id, use_epoch);

        let meta = arena.meta(id).expect("resource should exist");
        assert_eq!(meta.epoch_created, create_epoch, "created epoch should not change");
        assert_eq!(meta.epoch_last_used, use_epoch, "last_used epoch should be updated");
    }

    #[test]
    fn test_touch_nonexistent_does_nothing() {
        let mut arena = GpuResourceArena::new();
        let fake_id = GpuResourceId(9999);

        // Should not panic
        arena.touch(fake_id, FrameEpoch(100));

        // Arena should still be empty
        assert!(arena.is_empty());
    }

    #[test]
    fn test_meta_returns_none_for_nonexistent() {
        let arena = GpuResourceArena::new();
        let fake_id = GpuResourceId(42);

        assert!(arena.meta(fake_id).is_none());
    }

    #[test]
    fn test_gpu_resource_id_copy_and_hash() {
        use std::collections::HashSet;

        let id1 = GpuResourceId(42);
        let id2 = id1; // Copy
        let id3 = GpuResourceId(42);

        assert_eq!(id1, id2);
        assert_eq!(id1, id3);

        let mut set = HashSet::new();
        set.insert(id1);
        assert!(set.contains(&id2));
        assert!(set.contains(&id3));
    }

    #[test]
    fn test_all_resource_kinds() {
        let mut arena = GpuResourceArena::new();
        let epoch = FrameEpoch::zero();

        let kinds = [
            GpuResourceKind::Buffer,
            GpuResourceKind::Texture,
            GpuResourceKind::TextureView,
            GpuResourceKind::Sampler,
            GpuResourceKind::BindGroup,
            GpuResourceKind::Pipeline,
        ];

        for kind in kinds {
            let id = arena.register(kind, epoch);
            let meta = arena.meta(id).unwrap();
            assert_eq!(meta.kind, kind);
        }

        assert_eq!(arena.len(), 6);
    }
}
