//! Surface stack management for the compositor.
//!
//! RFC-HAL-081A: Ordered surface stack (frozen contract).
//! RFC-HAL-081B: Type-level surface role separation.

use super::contract::{
    BaseContract, Contract, Contracted, SceneKey, assert_base_contract_surface_count,
};
use super::surface::{SurfaceDescriptor, SurfaceId, SurfaceState, SurfaceVisibility};
use super::surface_role::BaseSurfaceTag;
use crate::core::math::RectF;
use std::sync::atomic::{AtomicU64, Ordering};

/// Global surface ID counter.
static NEXT_SURFACE_ID: AtomicU64 = AtomicU64::new(1);

/// Generate a unique surface ID.
fn next_surface_id() -> SurfaceId {
    SurfaceId::new(NEXT_SURFACE_ID.fetch_add(1, Ordering::Relaxed))
}

/// Ordered stack of compositor surfaces.
///
/// Maintains surfaces in z-order (lowest first) for composition.
/// Provides mutation APIs for surface management and immutable
/// snapshots for downstream consumers.
///
/// # Ordering Invariant
///
/// Surfaces are always ordered by z_index (ascending).
/// After any mutation that affects z_index, the stack is re-sorted.
#[derive(Debug, Default)]
pub struct SurfaceStack {
    /// Surfaces ordered by z_index (lowest first).
    surfaces: Vec<SurfaceState>,
    /// Flag indicating if the stack needs re-sorting.
    needs_sort: bool,
}

impl SurfaceStack {
    /// Create a new empty surface stack.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new surface and add it to the stack.
    ///
    /// The stack will be re-sorted to maintain z-order.
    ///
    /// # Arguments
    ///
    /// * `z_index` - Z-order for the surface (higher = on top)
    /// * `bounds` - Surface bounds in logical coordinates
    /// * `scene_key` - Scene key identifying content (must be non-zero)
    pub fn create_surface(&mut self, z_index: i32, bounds: RectF, scene_key: u64) -> SurfaceId {
        let id = next_surface_id();
        let state = SurfaceState::new(id, z_index, bounds, scene_key);
        self.surfaces.push(state);
        self.needs_sort = true;
        self.ensure_sorted();
        id
    }

    /// Remove a surface from the stack.
    ///
    /// Returns `true` if the surface was found and removed.
    pub fn destroy_surface(&mut self, id: SurfaceId) -> bool {
        if let Some(idx) = self.find_index(id) {
            self.surfaces.remove(idx);
            true
        } else {
            false
        }
    }

    /// Update a surface's z-index.
    ///
    /// The stack will be re-sorted.
    pub fn set_z_index(&mut self, id: SurfaceId, z_index: i32) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].z_index = z_index;
            self.needs_sort = true;
            self.ensure_sorted();
        }
    }

    /// Update a surface's bounds.
    pub fn set_bounds(&mut self, id: SurfaceId, bounds: RectF) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].bounds = bounds;
        }
    }

    /// Update a surface's clip rectangle.
    pub fn set_clip(&mut self, id: SurfaceId, clip: Option<RectF>) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].clip = clip;
        }
    }

    /// Update a surface's visibility.
    pub fn set_visibility(&mut self, id: SurfaceId, visibility: SurfaceVisibility) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].visibility = visibility;
        }
    }

    /// Update a surface's opacity.
    pub fn set_opacity(&mut self, id: SurfaceId, opacity: f32) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].opacity = opacity;
        }
    }

    /// Set the scene key for a surface.
    pub fn set_scene_key(&mut self, id: SurfaceId, scene_key: SceneKey) {
        if let Some(idx) = self.find_index(id) {
            self.surfaces[idx].scene_key = scene_key.get();
        }
    }

    /// Get a snapshot of the surface stack for rendering.
    ///
    /// The snapshot is an immutable, ordered list of surface descriptors.
    ///
    /// # Contract Enforcement
    ///
    /// Returns `SurfaceStackSnapshot<BaseContract>`, which enforces the single-surface
    /// constraint at the type level. Multi-surface would require a different method.
    pub fn snapshot(&self) -> SurfaceStackSnapshot<BaseContract> {
        // RFC-HAL-081A: Enforce single-surface constraint
        assert_base_contract_surface_count(self.surfaces.len());

        SurfaceStackSnapshot {
            surfaces: self.surfaces.iter().map(|s| s.to_descriptor()).collect(),
            _phase: Contracted::new(),
        }
    }

    /// Test-only snapshot that bypasses contract enforcement.
    ///
    /// This allows testing the SurfaceStack's internal ordering and visibility
    /// logic with multiple surfaces, which is valid for the data structure
    /// even though production code enforces single-surface contract.
    #[cfg(test)]
    pub fn snapshot_unchecked(&self) -> SurfaceStackSnapshot<BaseContract> {
        SurfaceStackSnapshot {
            surfaces: self.surfaces.iter().map(|s| s.to_descriptor()).collect(),
            _phase: Contracted::new(),
        }
    }

    /// Get the number of surfaces.
    pub fn len(&self) -> usize {
        self.surfaces.len()
    }

    /// Check if the stack is empty.
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }

    /// Check if a surface exists in the stack.
    pub fn contains(&self, id: SurfaceId) -> bool {
        self.find_index(id).is_some()
    }

    /// Get a surface state by ID (internal use).
    ///
    /// For external consumers, use `snapshot()` to get immutable descriptors.
    pub(super) fn get_state(&self, id: SurfaceId) -> Option<&SurfaceState> {
        self.find_index(id).map(|idx| &self.surfaces[idx])
    }

    /// Find the index of a surface by ID.
    fn find_index(&self, id: SurfaceId) -> Option<usize> {
        self.surfaces.iter().position(|s| s.id == id)
    }

    /// Ensure the stack is sorted by z_index.
    fn ensure_sorted(&mut self) {
        if self.needs_sort {
            self.surfaces.sort_by_key(|s| s.z_index);
            self.needs_sort = false;
        }
    }
}

/// Immutable snapshot of the surface stack.
///
/// This is the primary interface for downstream consumers
/// (DrawPlanBuilder, EventFlow router).
///
/// # Contract Parameterization
///
/// The `P` type parameter encodes the compositor contract at the type level:
/// - `SurfaceStackSnapshot<BaseContract>`: Single-surface constraint enforced
///
/// Multi-surface composition would require a different contract marker type.
/// This prevents unsupported multi-surface code from compiling without explicit
/// introduction of new contract marker types.
///
/// # Surface Role (RFC-HAL-081B)
///
/// Under `BaseContract`, all surfaces are `SurfaceDescriptor<BaseSurfaceTag>`.
/// Overlay surfaces (`OverlaySurfaceTag`) require `MultiSurfaceContract`.
///
/// # INV-COMP-P03 Compliance
///
/// The snapshot provides "ordered, inspectable SurfaceStack descriptors"
/// that upstream systems consume without compositor involvement in
/// the actual routing or rendering execution.
#[derive(Debug, Clone)]
pub struct SurfaceStackSnapshot<P: Contract = BaseContract> {
    /// Base surfaces (always present under any contract).
    surfaces: Vec<SurfaceDescriptor<BaseSurfaceTag>>,
    /// Phase marker for compile-time enforcement.
    _phase: Contracted<P>,
}

impl<P: Contract> SurfaceStackSnapshot<P> {
    /// Iterate over base surfaces in z-order (lowest first).
    pub fn iter(&self) -> impl Iterator<Item = &SurfaceDescriptor<BaseSurfaceTag>> {
        self.surfaces.iter()
    }

    /// Iterate over base surfaces in reverse z-order (highest first).
    ///
    /// Useful for hit-testing (by upstream systems, not compositor).
    pub fn iter_top_down(&self) -> impl Iterator<Item = &SurfaceDescriptor<BaseSurfaceTag>> {
        self.surfaces.iter().rev()
    }

    /// Get the number of base surfaces.
    pub fn len(&self) -> usize {
        self.surfaces.len()
    }

    /// Check if the snapshot is empty.
    pub fn is_empty(&self) -> bool {
        self.surfaces.is_empty()
    }

    /// Get visible base surfaces only.
    pub fn visible(&self) -> impl Iterator<Item = &SurfaceDescriptor<BaseSurfaceTag>> {
        self.surfaces.iter().filter(|s| s.is_visible())
    }

    /// Get a base surface by ID.
    pub fn get(&self, id: SurfaceId) -> Option<&SurfaceDescriptor<BaseSurfaceTag>> {
        self.surfaces.iter().find(|s| s.id == id)
    }

    /// Get a slice of all base surfaces.
    pub fn as_slice(&self) -> &[SurfaceDescriptor<BaseSurfaceTag>] {
        &self.surfaces
    }

    /// Get the phase name for debugging.
    pub fn phase_name(&self) -> &'static str {
        P::NAME
    }
}

impl<'a, P: Contract> IntoIterator for &'a SurfaceStackSnapshot<P> {
    type Item = &'a SurfaceDescriptor<BaseSurfaceTag>;
    type IntoIter = std::slice::Iter<'a, SurfaceDescriptor<BaseSurfaceTag>>;

    fn into_iter(self) -> Self::IntoIter {
        self.surfaces.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_surface_stack_ordering() {
        let mut stack = SurfaceStack::new();

        // scene_key=1 is the base surface key
        // Note: Uses snapshot_unchecked() to test multi-surface ordering logic
        // without triggering single-surface contract enforcement
        let id1 = stack.create_surface(10, RectF::new(0.0, 0.0, 100.0, 100.0), 1);
        let id2 = stack.create_surface(5, RectF::new(0.0, 0.0, 100.0, 100.0), 1);
        let id3 = stack.create_surface(15, RectF::new(0.0, 0.0, 100.0, 100.0), 1);

        let snapshot = stack.snapshot_unchecked();
        let surfaces: Vec<_> = snapshot.iter().collect();

        // Should be in z-order: 5, 10, 15
        assert_eq!(surfaces[0].z_index, 5);
        assert_eq!(surfaces[0].id, id2);
        assert_eq!(surfaces[1].z_index, 10);
        assert_eq!(surfaces[1].id, id1);
        assert_eq!(surfaces[2].z_index, 15);
        assert_eq!(surfaces[2].id, id3);
    }

    #[test]
    fn test_surface_visibility_filter() {
        let mut stack = SurfaceStack::new();

        // Note: Uses snapshot_unchecked() to test multi-surface visibility logic
        // without triggering single-surface contract enforcement
        let id1 = stack.create_surface(1, RectF::new(0.0, 0.0, 100.0, 100.0), 1);
        let id2 = stack.create_surface(2, RectF::new(0.0, 0.0, 100.0, 100.0), 1);

        stack.set_visibility(id1, SurfaceVisibility::Hidden);

        let snapshot = stack.snapshot_unchecked();
        let visible: Vec<_> = snapshot.visible().collect();

        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, id2);
    }

    #[test]
    fn test_surface_opacity() {
        let mut stack = SurfaceStack::new();
        let id = stack.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), 1);

        stack.set_opacity(id, 0.5);

        let snapshot = stack.snapshot();
        let surface = snapshot.get(id).unwrap();
        assert_eq!(surface.opacity, 0.5);
    }

    #[test]
    fn test_surface_occlusion() {
        let mut stack = SurfaceStack::new();
        let id = stack.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), 1);

        let snapshot = stack.snapshot();
        let surface = snapshot.get(id).unwrap();

        // Fully opaque, no clip = fully occluding
        assert!(surface.is_fully_occluding());

        // Make it semi-transparent
        stack.set_opacity(id, 0.5);
        let snapshot = stack.snapshot();
        let surface = snapshot.get(id).unwrap();
        assert!(!surface.is_fully_occluding());
    }

    // ========================================================================
    // RFC-HAL-081A Guards
    // ========================================================================

    /// Guard: snapshot_unchecked() is test-only (#[cfg(test)]).
    ///
    /// This method exists solely to allow testing multi-surface ordering logic
    /// without triggering contract enforcement. It is gated by #[cfg(test)]
    /// and cannot be called from production code.
    ///
    /// Evidence: The method is defined with #[cfg(test)] attribute.
    /// If this test compiles, snapshot_unchecked exists in test builds.
    /// Production builds will not have this method available.
    #[test]
    fn guard_snapshot_unchecked_is_test_only() {
        let stack = SurfaceStack::new();
        // This call compiles only because we're in #[cfg(test)]
        let _snapshot = stack.snapshot_unchecked();
        // In non-test builds, this method doesn't exist
    }
}
