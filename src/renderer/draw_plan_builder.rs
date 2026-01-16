//! RFC-HAL-084: DrawPlanBuilder — Build Phase Entry Point
//!
//! This module owns the Build phase, producing DrawPlan from SceneGraph.
//! It completely isolates scene consumption from the renderer.
//!
//! # Architectural Role
//!
//! ```text
//! SceneGraph/SceneCache
//!     ↓
//! DrawPlanBuilder::build()  ← This module
//!     ↓
//! DrawPlan (CPU-only, no GPU)
//!     ↓
//! WgpuRenderer::render()  (Compile + Execute)
//! ```
//!
//! # Invariants
//!
//! - INV-RG-002: DrawPlanBuilder is the ONLY consumer of SceneGraph
//! - WgpuRenderer never imports or sees SceneGraph
//! - DrawPlan can be constructed without GPU initialization
//! - Batcher is owned here, not by renderer

use crate::compositor::{
    AssertBaseContract, BaseContract, Contract, SceneKey, SurfaceStackSnapshot,
};
use crate::core::scene::SceneGraph;
use crate::renderer::batcher::Batcher;
use crate::renderer::draw_plan::DrawPlan;
use std::marker::PhantomData;

/// RFC-HAL-084: Build phase entry point.
///
/// Owns the Batcher and produces DrawPlan from SceneGraph.
/// This is the sole consumer of scene data in the render pipeline.
///
/// # Contract Parameterization (RFC-HAL-081A)
///
/// The `P` type parameter encodes the compositor contract at the type level:
/// - `DrawPlanBuilder<BaseContract>`: Produces current-contract compatible DrawPlans
///
/// Multi-surface composition would require a different contract marker type.
/// This prevents unsupported multi-surface code from compiling.
pub struct DrawPlanBuilder<P: Contract = BaseContract> {
    batcher: Batcher,
    _phase: PhantomData<P>,
}

impl<P: Contract> DrawPlanBuilder<P> {
    /// Create a new DrawPlanBuilder.
    pub fn new() -> Self {
        Self {
            batcher: Batcher::new(),
            _phase: PhantomData,
        }
    }
}

// ============================================================================
// RFC-HAL-081A Current Contract APIs (require AssertBaseContract bound)
// ============================================================================

impl<P: AssertBaseContract> DrawPlanBuilder<P> {
    /// Build a DrawPlan from a SceneGraph.
    ///
    /// # INV-RG-002 Compliance
    ///
    /// This is the ONLY place where SceneGraph is consumed.
    /// The returned DrawPlan contains no scene references.
    ///
    /// # No GPU Required
    ///
    /// This method does not require GPU initialization.
    /// Text quads are NOT built here (they require glyph atlas).
    /// The renderer builds text quads during Compile phase.
    ///
    /// # RFC-HAL-081A Deprecation
    ///
    /// **WARNING**: This method is deprecated. Use `build_with_surfaces()` instead
    /// to include compositor surfaces. Debug builds will panic if called.
    #[deprecated(
        since = "0.1.0",
        note = "RFC-HAL-081A: use build_with_surfaces() with mandatory SurfaceStackSnapshot"
    )]
    #[allow(unused_variables)]
    pub fn build(&mut self, _scene: &SceneGraph) -> DrawPlan<P> {
        // RFC-HAL-081A Contract Enforcement:
        // This method is FORBIDDEN. The compositor path is mandatory.
        // Use build_with_surfaces() with a SurfaceStackSnapshot.
        panic!(
            "RFC-HAL-081A violation: DrawPlanBuilder::build() is forbidden. \
             Use build_with_surfaces() with mandatory SurfaceStackSnapshot. \
             The non-compositor rendering path no longer exists."
        );
    }

    /// Build a DrawPlan from a SceneGraph with compositor surfaces.
    ///
    /// # RFC-HAL-081A Current Contract
    ///
    /// This method requires `P: AssertBaseContract` because it assumes single-surface
    /// rendering. Multi-surface support would require a different API and contract.
    ///
    /// RFC-HAL-081A: Renderer-level consumption of compositor surfaces.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene graph to build from
    /// * `surface_stack` - Compositor surface stack (MANDATORY)
    ///
    /// # One-Way Data Flow (INV-COMP-P03, INV-COMP-P04)
    ///
    /// This method establishes the Compositor → Renderer data flow:
    /// - Compositor exposes SurfaceStackSnapshot (via SceneFrame)
    /// - DrawPlanBuilder consumes it (this method)
    /// - DrawPlan carries it to renderer
    /// - Renderer uses it for surface-level composition
    ///
    /// # Contract Enforcement
    ///
    /// Surface stack is MANDATORY. There is no Option - the compositor path
    /// is the only valid path.
    ///
    /// # Contract Parameterization
    ///
    /// The contract parameter `P` flows through from the builder to the
    /// surface stack and output DrawPlan, ensuring type-level consistency.
    pub fn build_with_surfaces(
        &mut self,
        scene: &SceneGraph,
        surface_stack: SurfaceStackSnapshot<P>,
    ) -> DrawPlan<P> {
        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();

        // RFC-HAL-081A: Validate single visible surface
        // The scene_key MUST come from the compositor, not from defaults.
        #[cfg(debug_assertions)]
        {
            let visible_surfaces: Vec<_> =
                surface_stack.iter().filter(|s| s.is_visible()).collect();
            assert!(
                visible_surfaces.len() == 1,
                "RFC-HAL-081A violation: Expected exactly 1 visible surface, found {}. \
                 Current contract enforces single-surface rendering.",
                visible_surfaces.len()
            );
        }

        // RFC-HAL-081A: Set scene_key from compositor surface stack.
        // This makes the source of scene_key explicit - it comes from the compositor,
        // not from hardcoded defaults in the renderer.
        let base_surface = surface_stack
            .iter()
            .find(|s| s.is_visible())
            .expect("RFC-HAL-081A violation: No visible surface in stack");
        // Convert raw u64 to typed SceneKey with explicit compositor boundary check
        let scene_key = SceneKey::try_new(base_surface.scene_key)
            .expect("RFC-HAL-081A violation: compositor provided scene_key = 0");
        self.batcher.set_scene_key(scene_key);

        self.batcher.flatten_scene(&scene.root);
        let frame_batches = self.batcher.build_batches();

        // Collect primitives from batcher
        let primitives = self.batcher.primitives().to_vec();

        DrawPlan {
            primitives,
            path_draws: frame_batches.paths.clone(),
            path_clips: frame_batches.path_clips.clone(),
            batches: frame_batches.batches.clone(),
            total_vertices: frame_batches.total_vertices,
            total_indices: frame_batches.total_indices,
            clear_color: scene.clear_color,
            surface_stack,
        }
    }
}

impl<P: Contract> Default for DrawPlanBuilder<P> {
    fn default() -> Self {
        Self::new()
    }
}
