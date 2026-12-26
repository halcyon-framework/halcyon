//! Staging buffer reuse for CPU-to-GPU copies (SPEC-HAL-040).
//!
//! The pool holds free handles. The renderer tracks completion of the original
//! submission, then requests a write remap. It returns the handle after a
//! successful remap.

use super::{
    FrameEpoch,
    gpu_arena::{GpuResourceArena, GpuResourceId, GpuResourceKind},
};

fn align_up(value: u64, alignment: u64) -> u64 {
    debug_assert!(alignment.is_power_of_two());
    (value + alignment - 1) & !(alignment - 1)
}

fn size_class(value: u64) -> u64 {
    let aligned = align_up(value.max(wgpu::MAP_ALIGNMENT), wgpu::MAP_ALIGNMENT);
    aligned.checked_next_power_of_two().unwrap_or(aligned)
}

/// A staging allocation handed out by the pool and returned explicitly for reuse.
#[derive(Debug)]
pub struct StagingBufferHandle {
    /// Registration ID for the buffer in the arena that issued it.
    pub id: GpuResourceId,

    /// Backing buffer for mapped staging writes and copy-source use.
    pub buffer: wgpu::Buffer,

    /// Allocation capacity in bytes.
    pub size: u64,
}

/// Free staging handles available for size-based reuse.
///
/// [`Self::alloc`] reuses a fitting buffer or creates one. The caller returns
/// buffers through [`Self::recycle`] when they are ready for mapped writes.
pub struct StagingBufferPool {
    /// Pool of free buffers ready for reuse.
    free:        Vec<StagingBufferHandle>,
    /// Total bytes allocated by the pool (for debugging/profiling).
    total_bytes: u64,
}

impl StagingBufferPool {
    /// Starts with an empty free list and zero allocated bytes.
    pub fn new() -> Self {
        Self {
            free:        Vec::new(),
            total_bytes: 0,
        }
    }

    /// Acquires a staging buffer for the requested byte capacity.
    ///
    /// The size class raises `min_size` to at least `wgpu::MAP_ALIGNMENT` and
    /// aligns it to a multiple of that value. It uses the next power of two
    /// when representable, or the aligned size otherwise.
    ///
    /// The smallest free buffer that fits the class is returned as supplied,
    /// retaining its capacity, arena registration and mapping state.
    ///
    /// If no buffer fits, the pool creates a `COPY_SRC | MAP_WRITE` buffer
    /// of that size class, mapped at creation, and registers it at `epoch`.
    pub fn alloc(&mut self, device: &wgpu::Device, arena: &mut GpuResourceArena, epoch: FrameEpoch, min_size: u64) -> StagingBufferHandle {
        let min_size = size_class(min_size);

        // Best-fit preserves the request-size multiset across repeated frames.
        // First-fit can consume a larger class for a smaller request and force an
        // otherwise unnecessary allocation later in the same frame.
        if let Some(idx) = self
            .free
            .iter()
            .enumerate()
            .filter(|(_, handle)| handle.size >= min_size)
            .min_by_key(|(_, handle)| handle.size)
            .map(|(idx, _)| idx)
        {
            return self.free.swap_remove(idx);
        }

        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label:              Some("Staging Buffer"),
            size:               min_size,
            usage:              wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::MAP_WRITE,
            mapped_at_creation: true,
        });

        let id = arena.register(GpuResourceKind::Buffer, epoch);
        self.total_bytes += min_size;

        StagingBufferHandle { id, buffer, size: min_size }
    }

    /// Adds the supplied handle to the free list.
    ///
    /// The caller supplies a handle compatible with the device and arena
    /// after any submitted GPU use has completed. The buffer must already
    /// be mapped and ready for writes.
    pub fn recycle(&mut self, handle: StagingBufferHandle) {
        self.free.push(handle);
    }

    /// Get the number of free buffers in the pool.
    #[cfg(test)]
    pub fn free_count(&self) -> usize {
        self.free.len()
    }

    /// Get the total bytes allocated by the pool.
    #[cfg(test)]
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

impl Default for StagingBufferPool {
    /// Creates the empty pool returned by [`StagingBufferPool::new`].
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_new_is_empty() {
        let pool = StagingBufferPool::new();
        assert_eq!(pool.free_count(), 0);
        assert_eq!(pool.total_bytes(), 0);
    }

    // Note: Full alloc/recycle tests require a wgpu device,
    // which isn't available in unit tests without GPU initialization.
}
