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

use crate::compositor::{Phase, Phase1, SurfaceStackSnapshot};
use crate::core::scene::SceneGraph;
use crate::renderer::batcher::Batcher;
use crate::renderer::draw_plan::DrawPlan;
use std::marker::PhantomData;

/// RFC-HAL-084: Build phase entry point.
///
/// Owns the Batcher and produces DrawPlan from SceneGraph.
/// This is the sole consumer of scene data in the render pipeline.
///
/// # Phase Parameterization (RFC-HAL-081A)
///
/// The `P` type parameter encodes the compositor phase at the type level:
/// - `DrawPlanBuilder<Phase1>`: Produces Phase-1 compatible DrawPlans
/// - `DrawPlanBuilder<Phase2>`: Multi-surface support (future)
///
/// This prevents Phase-2 code from accidentally using Phase-1 builders.
pub struct DrawPlanBuilder<P: Phase = Phase1> {
    batcher: Batcher,
    _phase: PhantomData<P>,
}

impl<P: Phase> DrawPlanBuilder<P> {
    /// Create a new DrawPlanBuilder.
    pub fn new() -> Self {
        Self {
            batcher: Batcher::new(),
            _phase: PhantomData,
        }
    }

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
    /// # RFC-HAL-081A Phase-1 Deprecation
    ///
    /// **WARNING**: This method is deprecated for production use after Phase-1.
    /// Use `build_with_surfaces()` instead to include compositor surfaces.
    /// Debug builds will panic if this method is called after Phase-1.
    #[deprecated(
        since = "0.1.0",
        note = "RFC-HAL-081A Phase-1 forbidden: use build_with_surfaces() with mandatory SurfaceStackSnapshot"
    )]
    #[allow(unused_variables)]
    pub fn build(&mut self, _scene: &SceneGraph) -> DrawPlan<P> {
        // RFC-HAL-081A Phase-1 Contract Enforcement:
        // This method is FORBIDDEN in Phase-1. The compositor path is mandatory.
        // Use build_with_surfaces() with a SurfaceStackSnapshot.
        panic!(
            "RFC-HAL-081A Phase-1 violation: DrawPlanBuilder::build() is forbidden. \
             Use build_with_surfaces() with mandatory SurfaceStackSnapshot<Phase1>. \
             The non-compositor rendering path no longer exists."
        );
    }

    /// Build a DrawPlan from a SceneGraph with compositor surfaces.
    ///
    /// RFC-HAL-081A Phase 1: Renderer-level consumption of compositor surfaces.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene graph to build from
    /// * `surface_stack` - Compositor surface stack (MANDATORY in Phase-1)
    ///
    /// # One-Way Data Flow (INV-COMP-P03, INV-COMP-P04)
    ///
    /// This method establishes the Compositor → Renderer data flow:
    /// - Compositor exposes SurfaceStackSnapshot (via SceneFrame)
    /// - DrawPlanBuilder consumes it (this method)
    /// - DrawPlan carries it to renderer
    /// - Renderer uses it for surface-level composition
    ///
    /// # Phase-1 Enforcement
    ///
    /// Surface stack is MANDATORY. There is no Option - the compositor path
    /// is the only valid path in Phase-1.
    ///
    /// # Phase Parameterization
    ///
    /// The phase parameter `P` flows through from the builder to the
    /// surface stack and output DrawPlan, ensuring type-level consistency.
    pub fn build_with_surfaces(
        &mut self,
        scene: &SceneGraph,
        surface_stack: SurfaceStackSnapshot<P>,
    ) -> DrawPlan<P> {
        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();

        // RFC-HAL-081A: Set scene_key from compositor surface stack.
        // Phase-1: Extract scene_key from the base surface (should be 1).
        // This makes the source of scene_key explicit - it comes from the compositor,
        // not from hardcoded defaults in the renderer.
        // Find the visible base surface and use its scene_key
        // Phase-1: There should be exactly one visible surface with scene_key=1
        if let Some(base_surface) = surface_stack.iter().find(|s| s.is_visible()) {
            self.batcher.set_scene_key(base_surface.scene_key);
        }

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

impl<P: Phase> Default for DrawPlanBuilder<P> {
    fn default() -> Self {
        Self::new()
    }
}
