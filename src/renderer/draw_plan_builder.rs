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
    pub fn build(&mut self, _scene: &SceneGraph) -> DrawPlan<P> {
        // RFC-HAL-081A Phase-1 Contract Enforcement:
        // After Phase-1, the legacy non-compositor path is forbidden in production.
        // Use build_with_surfaces() to include compositor surface stack.
        #[cfg(debug_assertions)]
        panic!(
            "RFC-HAL-081 Phase-1 violation: DrawPlanBuilder::build() called without compositor surfaces. \
             After Phase-1, use build_with_surfaces() to include compositor surface stack. \
             The non-compositor rendering path is now illegal."
        );

        #[cfg(not(debug_assertions))]
        self.build_with_surfaces(_scene, None)
    }

    /// Build a DrawPlan from a SceneGraph with optional compositor surfaces.
    ///
    /// RFC-HAL-081A Phase 1: Renderer-level consumption of compositor surfaces.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene graph to build from
    /// * `surface_stack` - Optional compositor surface stack for surface-level composition
    ///
    /// # One-Way Data Flow (INV-COMP-P03, INV-COMP-P04)
    ///
    /// This method establishes the Compositor → Renderer data flow:
    /// - Compositor exposes SurfaceStackSnapshot (via SceneFrame)
    /// - DrawPlanBuilder consumes it (this method)
    /// - DrawPlan carries it to renderer
    /// - Renderer uses it for surface-level composition
    ///
    /// # Phase 1 Scope
    ///
    /// Surface stack is passed through for architectural correctness.
    /// Full surface-isolated rendering (each surface as independent submission)
    /// is Phase 2+ work.
    ///
    /// # Phase Parameterization
    ///
    /// The phase parameter `P` flows through from the builder to the
    /// surface stack and output DrawPlan, ensuring type-level consistency.
    pub fn build_with_surfaces(
        &mut self,
        scene: &SceneGraph,
        surface_stack: Option<SurfaceStackSnapshot<P>>,
    ) -> DrawPlan<P> {
        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();

        // RFC-HAL-081A: Set scene_key from compositor surface stack (if provided).
        // Phase-1: Extract scene_key from the base surface (should be 1).
        // This makes the source of scene_key explicit - it comes from the compositor,
        // not from hardcoded defaults in the renderer.
        if let Some(ref stack) = surface_stack {
            // Find the visible base surface and use its scene_key
            // Phase-1: There should be exactly one visible surface with scene_key=1
            if let Some(base_surface) = stack.iter().find(|s| s.is_visible()) {
                self.batcher.set_scene_key(base_surface.scene_key);
            }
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
