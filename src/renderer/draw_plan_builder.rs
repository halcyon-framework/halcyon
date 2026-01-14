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

use crate::core::scene::{SceneGraph, SceneNode};
use crate::renderer::batcher::Batcher;
use crate::renderer::draw_plan::DrawPlan;

/// RFC-HAL-084: Build phase entry point.
///
/// Owns the Batcher and produces DrawPlan from SceneGraph.
/// This is the sole consumer of scene data in the render pipeline.
pub struct DrawPlanBuilder {
    batcher: Batcher,
}

impl DrawPlanBuilder {
    /// Create a new DrawPlanBuilder.
    pub fn new() -> Self {
        Self {
            batcher: Batcher::new(),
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
    pub fn build(&mut self, scene: &SceneGraph) -> DrawPlan {
        // RFC-HAL-027: Flatten scene and build batches
        self.batcher.begin_frame();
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
        }
    }
}

impl Default for DrawPlanBuilder {
    fn default() -> Self {
        Self::new()
    }
}
