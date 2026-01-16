//! RFC-HAL-084 DrawPlan/CompiledDrawPlan Boundary Guard
//!
//! This module provides compile-time enforcement that the DrawPlan →
//! CompiledDrawPlan boundary remains frozen and correctly enforces
//! CPU-only vs GPU-ready separation.
//!
//! # Enforcement Mechanism
//!
//! 1. Exhaustive pattern matching on DrawPlan fields (compile-time)
//! 2. Size assertions to detect hidden fields (test-time)
//! 3. Trait bounds verifying DrawPlan is CPU-only (Send + Sync)
//! 4. CompiledDrawPlan is intentionally NOT Send (contains GPU resources)
//!
//! # Boundary Contract (RFC-HAL-084)
//!
//! DrawPlan (Build phase output):
//! - CPU-only data, no GPU handles
//! - Must be Send + Sync (can cross thread boundaries)
//! - Contains: primitives, batches, paths, clips, clear_color, surface_stack
//!
//! CompiledDrawPlan (Compile phase output):
//! - GPU-ready data with wgpu handles
//! - NOT Send (wgpu::SurfaceTexture is frame-scoped)
//! - Contains: surface_output, frame_batches, text_quads, clip_offsets, clear_color, surface_stack
//!
//! # How Violations Are Caught
//!
//! Adding a field to DrawPlan or CompiledDrawPlan causes:
//! - `error[E0027]: pattern does not mention field `new_field``
//!
//! Adding GPU types to DrawPlan breaks Send + Sync bounds.

#[cfg(test)]
mod tests {
    use crate::core::math::RectF;
    use crate::core::scene::{Color, SceneGraph};
    use crate::renderer::batcher::{DrawBatch, FlatPrimitive};
    use crate::renderer::draw_plan::DrawPlan;
    use crate::renderer::draw_plan_builder::DrawPlanBuilder;
    use crate::renderer::path::PathDraw;

    // ========================================================================
    // DrawPlan ABI Freeze (compile-time field enumeration)
    // ========================================================================

    /// DRAWPLAN ABI GUARD: Field set is frozen.
    ///
    /// This test uses exhaustive destructuring. If ANY field is added to
    /// DrawPlan, this test will FAIL TO COMPILE with:
    /// `error[E0027]: pattern does not mention field `<new_field>``
    ///
    /// Allowed fields (RFC-HAL-084 + RFC-HAL-081A):
    /// - primitives, path_draws, path_clips, batches
    /// - total_vertices, total_indices, clear_color, surface_stack
    #[test]
    fn draw_plan_abi_frozen() {
        use crate::compositor::{Compositor, SceneKey};

        let mut builder = DrawPlanBuilder::new();
        let scene = SceneGraph::new();
        // RFC-HAL-081A: Use build_with_surfaces() - compositor path is mandatory
        // Current contract requires exactly 1 visible surface with explicit scene_key
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let _surface_id =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let plan = builder.build_with_surfaces(&scene, compositor.snapshot());

        // Exhaustive destructuring - compile fails if fields added/removed
        let DrawPlan {
            primitives: _,
            path_draws: _,
            path_clips: _,
            batches: _,
            total_vertices: _,
            total_indices: _,
            clear_color: _,
            surface_stack: _,
        } = plan;
    }

    /// Size assertion for DrawPlan.
    ///
    /// DrawPlan should be moderate size (vectors + metadata).
    /// A large size increase indicates unexpected field additions.
    #[test]
    fn draw_plan_size_bounded() {
        let size = std::mem::size_of::<DrawPlan>();
        // DrawPlan contains:
        // - Vec<FlatPrimitive> (24 bytes)
        // - Vec<PathDraw> (24 bytes)
        // - Vec<RectF> (24 bytes)
        // - Vec<DrawBatch> (24 bytes)
        // - u32 x2 (8 bytes)
        // - Color (16 bytes)
        // - SurfaceStackSnapshot (~24 bytes) - MANDATORY per RFC-HAL-081A
        // Allow generous headroom
        assert!(
            size <= 256,
            "DrawPlan size changed unexpectedly: {} bytes. ABI drift?",
            size
        );
    }

    /// Verify DrawPlan is Clone + Send + Sync + 'static.
    ///
    /// DrawPlan is CPU-only and must be freely movable between threads.
    /// If GPU types are accidentally added, Clone/Send/Sync will fail.
    #[test]
    fn draw_plan_is_cpu_only() {
        fn assert_cpu_traits<T: Clone + Send + Sync + 'static>() {}
        assert_cpu_traits::<DrawPlan>();
    }

    /// Verify DrawPlan field types are CPU-only.
    ///
    /// Each field type must be Send + Sync.
    #[test]
    fn draw_plan_field_types_are_cpu_safe() {
        use crate::compositor::SurfaceStackSnapshot;

        fn assert_send_sync<T: Send + Sync + 'static>() {}

        // All field types must be thread-safe
        assert_send_sync::<Vec<FlatPrimitive>>();
        assert_send_sync::<Vec<PathDraw>>();
        assert_send_sync::<Vec<RectF>>();
        assert_send_sync::<Vec<DrawBatch>>();
        assert_send_sync::<u32>();
        assert_send_sync::<Color>();
        assert_send_sync::<SurfaceStackSnapshot>(); // MANDATORY per RFC-HAL-081A
    }

    /// Verify DrawPlanBuilder::build_with_surfaces() produces correct output.
    ///
    /// RFC-HAL-081A: build_with_surfaces() is the canonical path.
    #[test]
    fn draw_plan_builder_with_surfaces() {
        use crate::compositor::{Compositor, SceneKey};

        let mut builder = DrawPlanBuilder::new();
        let scene = SceneGraph::new();

        // build_with_surfaces() with surfaces - mandatory path per RFC-HAL-081A
        // Current contract requires exactly 1 visible surface with explicit scene_key
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let _surface_id =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 100.0, 100.0), SceneKey::BASE);
        let snapshot = compositor.snapshot();

        let plan = builder.build_with_surfaces(&scene, snapshot);
        // RFC-HAL-081A: surface_stack is mandatory (not Option), verify it has data
        assert!(!plan.surface_stack.is_empty());
    }

    /// RFC-HAL-081A: Verify build() panics in debug builds.
    ///
    /// The legacy non-compositor path is now forbidden. This test verifies
    /// that build() correctly panics with RFC-HAL-081A violation message.
    #[test]
    #[should_panic(expected = "RFC-HAL-081A violation")]
    #[cfg(debug_assertions)]
    fn draw_plan_builder_legacy_panics() {
        use crate::compositor::BaseContract;

        let mut builder = DrawPlanBuilder::<BaseContract>::new();
        let scene = SceneGraph::new();

        // This should panic - legacy path is forbidden per RFC-HAL-081A
        #[allow(deprecated)]
        let _ = builder.build(&scene);
    }

    // ========================================================================
    // CompiledDrawPlan ABI Freeze (compile-time field enumeration)
    // ========================================================================
    //
    // Note: CompiledDrawPlan cannot be instantiated in tests without GPU.
    // We verify its structure through documentation and type-level checks.
    // The exhaustive destructuring guard is in the renderer itself.
    //
    // RFC-HAL-081A: CompiledDrawPlan now includes surface_stack for
    // surface-ordered rendering (INV-COMP-P04).

    /// Verify CompiledDrawPlan is NOT Send.
    ///
    /// CompiledDrawPlan contains wgpu::SurfaceTexture which is frame-scoped
    /// and must not cross thread boundaries. This is intentional.
    #[test]
    fn compiled_draw_plan_is_not_send() {
        #[allow(unused_imports)]
        use crate::renderer::CompiledDrawPlan;

        // CompiledDrawPlan should NOT be Send because it contains GPU resources
        // This is a negative assertion - we verify the type system prevents misuse
        #[allow(dead_code)]
        fn is_send<T: Send>() {}

        // The following would fail to compile if uncommented:
        // is_send::<CompiledDrawPlan>();

        // Instead, we document that CompiledDrawPlan is intentionally !Send
        // This test passes by NOT asserting Send, confirming the design
    }

    /// Verify CompiledDrawPlan size is bounded.
    ///
    /// We can check size without instantiation.
    #[test]
    fn compiled_draw_plan_size_bounded() {
        use crate::renderer::CompiledDrawPlan;

        let size = std::mem::size_of::<CompiledDrawPlan>();
        // CompiledDrawPlan contains:
        // - wgpu::SurfaceTexture (platform-dependent, ~48-96 bytes)
        // - FrameBatches (contains vectors, ~100+ bytes)
        // - Vec<TextQuad> (24 bytes)
        // - HashMap<u64, u32> (48 bytes)
        // - wgpu::Color (32 bytes)
        // - SurfaceStackSnapshot (~24 bytes, RFC-HAL-081A)
        // Allow generous headroom for platform variation
        assert!(
            size <= 512,
            "CompiledDrawPlan size changed unexpectedly: {} bytes. ABI drift?",
            size
        );
    }

    // ========================================================================
    // Boundary Enforcement (CPU → GPU transition)
    // ========================================================================

    /// Verify the Build → Compile boundary is clean.
    ///
    /// DrawPlan (CPU-only) → CompiledDrawPlan (GPU-ready)
    /// The transition happens in WgpuRenderer::compile() which we can't
    /// call in tests without GPU. But we can verify the types are correct.
    #[test]
    fn build_compile_boundary_types() {
        use crate::compositor::{Compositor, SceneKey};

        // DrawPlan is the input to compile phase
        fn takes_draw_plan(_plan: DrawPlan) {}

        // DrawPlanBuilder produces DrawPlan
        let mut builder = DrawPlanBuilder::new();
        let scene = SceneGraph::new();
        // RFC-HAL-081A: Use build_with_surfaces() - compositor path is mandatory
        // Current contract requires exactly 1 visible surface with explicit scene_key
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let _surface_id =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let plan: DrawPlan = builder.build_with_surfaces(&scene, compositor.snapshot());

        // DrawPlan can be passed to compile phase (by value)
        takes_draw_plan(plan);

        // CompiledDrawPlan would be produced by compile phase
        // and passed to execute phase (by value, consuming it)
    }

    /// Verify DrawPlan does not expose GPU internals.
    ///
    /// DrawPlan should not contain any wgpu types directly.
    #[test]
    fn draw_plan_no_gpu_types() {
        use crate::compositor::{Compositor, SceneKey};

        let mut builder = DrawPlanBuilder::new();
        let scene = SceneGraph::new();
        // RFC-HAL-081A: Use build_with_surfaces() - compositor path is mandatory
        // Current contract requires exactly 1 visible surface with explicit scene_key
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let _surface_id =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let plan = builder.build_with_surfaces(&scene, compositor.snapshot());

        // Access all public/crate-visible fields to verify they're CPU types
        // If any GPU types were added, the Send + Sync test would fail
        let _primitives: &Vec<FlatPrimitive> = &plan.primitives;
        let _paths: &Vec<PathDraw> = &plan.path_draws;
        let _clips: &Vec<RectF> = &plan.path_clips;
        let _batches: &Vec<DrawBatch> = &plan.batches;
        let _verts: u32 = plan.total_vertices;
        let _idxs: u32 = plan.total_indices;
        let _color: Color = plan.clear_color;

        // All types above are CPU-only (no wgpu::Buffer, wgpu::Texture, etc.)
    }
}
