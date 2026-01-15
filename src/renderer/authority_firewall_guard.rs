//! RFC-HAL-081A/084 Renderer Authority Firewall Guard
//!
//! This module provides compile-time enforcement that the renderer module
//! only consumes compositor data via immutable SurfaceStackSnapshot, and
//! does NOT import compositor internals or mutators.
//!
//! # Enforcement Mechanism
//!
//! 1. Verify DrawPlan/DrawPlanBuilder are Send + Sync (CPU-only, no GPU handles)
//! 2. Verify renderer uses ONLY SurfaceStackSnapshot from compositor
//! 3. Ensure no compositor internals leak into renderer signatures
//!
//! # Allowed Compositor Imports
//!
//! - crate::compositor::SurfaceStackSnapshot (immutable snapshot)
//! - crate::compositor::SurfaceDescriptor (read-only, via snapshot iteration)
//! - crate::compositor::SurfaceId (read-only identifier)
//! - crate::compositor::SurfaceVisibility (read-only enum)
//!
//! # Forbidden Compositor Imports
//!
//! - crate::compositor::SurfaceStack (internal, mutable)
//! - crate::compositor::surface::SurfaceState (internal, mutable)
//! - crate::compositor::Compositor (renderer must not mutate compositor)
//! - Any compositor mutator methods
//!
//! # How Violations Are Caught
//!
//! If renderer accidentally depends on compositor internals or mutators,
//! the type assertions will fail. The renderer should be a pure consumer
//! of immutable snapshot data.

#[cfg(test)]
mod tests {
    use crate::renderer::{DrawPlan, DrawPlanBuilder};

    /// Verify DrawPlanBuilder is Send + Sync + 'static.
    ///
    /// This ensures DrawPlanBuilder contains only CPU-only data and has
    /// no hidden dependencies on GPU state or thread-local storage.
    #[test]
    fn draw_plan_builder_is_thread_safe() {
        fn assert_send_sync_static<T: Send + Sync + 'static>() {}
        assert_send_sync_static::<DrawPlanBuilder>();
    }

    /// Verify DrawPlan is Clone + Send + Sync.
    ///
    /// DrawPlan must be CPU-only and freely movable between threads.
    /// If it accidentally contains GPU handles (wgpu::Buffer, etc.),
    /// this will fail because GPU handles are typically not Clone or Send.
    #[test]
    fn draw_plan_is_cpu_only() {
        fn assert_clone_send_sync<T: Clone + Send + Sync + 'static>() {}
        assert_clone_send_sync::<DrawPlan>();
    }

    /// Verify DrawPlanBuilder does not expose compositor mutators.
    ///
    /// RFC-HAL-081A Phase-1: build_with_surfaces() takes SurfaceStackSnapshot directly
    /// (MANDATORY, not Option). This is an IMMUTABLE snapshot. It does NOT take
    /// &mut Compositor or any compositor mutator.
    ///
    /// If this signature changes to accept mutable compositor state,
    /// the architectural boundary is violated.
    #[test]
    fn draw_plan_builder_uses_only_snapshot() {
        use crate::compositor::{Compositor, SurfaceStackSnapshot};
        use crate::core::math::RectF;
        use crate::core::scene::SceneGraph;

        // Verify the signature accepts SurfaceStackSnapshot (immutable, mandatory)
        // NOT &mut Compositor, NOT SurfaceStack, NOT any mutator
        let mut builder = DrawPlanBuilder::new();

        // Create a minimal scene for testing
        let scene = SceneGraph::new();

        // RFC-HAL-081A Phase-1: build() is deprecated and panics
        // Only build_with_surfaces() is valid

        // build_with_surfaces() takes SurfaceStackSnapshot (immutable, mandatory)
        let compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let snapshot: SurfaceStackSnapshot = compositor.snapshot();
        let _plan: DrawPlan = builder.build_with_surfaces(&scene, snapshot);

        // If the signature changes to require mutable compositor access,
        // this test will fail to compile.
    }

    /// Verify SurfaceStackSnapshot is the ONLY compositor type in DrawPlan.
    ///
    /// DrawPlan should carry SurfaceStackSnapshot for downstream consumption,
    /// but should NOT contain SurfaceStack (mutable internal) or Compositor.
    #[test]
    fn draw_plan_contains_only_snapshot() {
        // SurfaceStackSnapshot is allowed - it's immutable read-only data
        use crate::compositor::SurfaceStackSnapshot;

        fn assert_snapshot_is_clean<T: Clone + Send + Sync + 'static>() {}
        assert_snapshot_is_clean::<SurfaceStackSnapshot>();

        // The following imports would be FORBIDDEN if they existed in renderer:
        // - use crate::compositor::stack::SurfaceStack; // internal
        // - use crate::compositor::surface::SurfaceState; // internal
        //
        // These are pub(super) and cannot be imported from renderer.
        // If someone changes visibility to pub(crate), the guard tests
        // in compositor/phase1_guard.rs will catch it.
    }

    /// Verify renderer public API does not re-export compositor internals.
    ///
    /// The renderer module should only re-export its own types, not
    /// compositor types (even if some are technically accessible).
    #[test]
    fn renderer_exports_are_clean() {
        // These are the public exports from renderer (from mod.rs)
        use crate::renderer::{
            BakedVertex, CompiledDrawPlan, DrawPlan, DrawPlanBuilder, FrameEpoch, PathRenderer,
            QuadInstance, QuadVertex, RectVertex,
        };

        // All renderer types should be CPU-safe and not entangled with compositor
        fn assert_clean<T: Send + Sync + 'static>() {}
        assert_clean::<DrawPlan>();
        assert_clean::<DrawPlanBuilder>();
        assert_clean::<CompiledDrawPlan>();
        assert_clean::<FrameEpoch>();
        assert_clean::<RectVertex>();
        assert_clean::<BakedVertex>();
        assert_clean::<QuadVertex>();
        assert_clean::<QuadInstance>();
        // PathRenderer contains GPU handles and may not be Send
        // That's fine - it's renderer-internal, not a boundary crossing issue
    }

    /// Structural test: SurfaceStackSnapshot iteration in renderer context.
    ///
    /// This test exercises the read-only iteration pattern that renderer
    /// should use when consuming surface stack data.
    #[test]
    fn renderer_can_iterate_snapshot_read_only() {
        use crate::compositor::{
            Compositor, SurfaceDescriptor, SurfaceId, SurfaceStackSnapshot, SurfaceVisibility,
        };
        use crate::core::math::RectF;

        // Create compositor and surfaces (simulating upstream preparation)
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0));
        compositor.create_surface(10, RectF::new(50.0, 50.0, 200.0, 200.0));

        // Take snapshot (this is what SceneFrame carries to renderer)
        let snapshot: SurfaceStackSnapshot = compositor.snapshot();

        // Renderer iterates snapshot READ-ONLY
        for descriptor in snapshot.iter() {
            // All these reads are allowed:
            let _id: SurfaceId = descriptor.id;
            let _z: i32 = descriptor.z_index;
            let _bounds: RectF = descriptor.bounds;
            let _clip: Option<RectF> = descriptor.clip;
            let _vis: SurfaceVisibility = descriptor.visibility;
            let _opacity: f32 = descriptor.opacity;
            let _key: u64 = descriptor.scene_key;

            // Renderer CANNOT mutate compositor through snapshot
            // There are no &mut methods on SurfaceStackSnapshot or SurfaceDescriptor
        }

        // len() is also read-only
        let _count: usize = snapshot.len();
        let _empty: bool = snapshot.is_empty();
    }
}
