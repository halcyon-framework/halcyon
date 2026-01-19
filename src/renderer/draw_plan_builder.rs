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
//! DrawPlanBuilder::build_multi()  ← This module
//!     ↓
//! DrawPlan (CPU-only, no GPU)
//!     ↓
//! WgpuRenderer::compile_multi() + render_multi()
//! ```
//!
//! # Invariants
//!
//! - INV-RG-002: DrawPlanBuilder is the ONLY consumer of SceneGraph
//! - WgpuRenderer never imports or sees SceneGraph
//! - DrawPlan can be constructed without GPU initialization
//! - Batcher is owned here, not by renderer

use crate::compositor::{Contract, MultiSurfaceContract, SceneKey, SurfaceStackSnapshot};
use crate::core::scene::SceneGraph;
use crate::renderer::batcher::Batcher;
use crate::renderer::draw_plan::DrawPlan;
use std::marker::PhantomData;

/// RFC-HAL-084: Build phase entry point.
///
/// Owns the Batcher and produces DrawPlan from SceneGraph.
/// This is the sole consumer of scene data in the render pipeline.
///
/// # Contract Parameterization (RFC-HAL-081B)
///
/// The `P` type parameter encodes the compositor contract at the type level.
/// Use `build_multi()` for all rendering — one window is simply N=1 targets.
pub struct DrawPlanBuilder<P: Contract = MultiSurfaceContract> {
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
// RFC-HAL-081B Multi-Surface Contract APIs (Production Path)
// ============================================================================

impl DrawPlanBuilder<MultiSurfaceContract> {
    /// Build a DrawPlan for multi-surface rendering (RFC-HAL-081B).
    ///
    /// # Multi-Surface Contract
    ///
    /// This method permits multiple base surfaces. Each surface has its own
    /// scene_key for content routing during render.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene graph to build from
    /// * `surface_stack` - Compositor surface stack with one or more surfaces
    pub fn build_multi(
        &mut self,
        scene: &SceneGraph,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
    ) -> DrawPlan<MultiSurfaceContract> {
        // RFC-HAL-081B: Multiple surfaces permitted. Pick first visible for batching.
        // In a full implementation, content would be routed per-surface by scene_key.
        let visible_surfaces: Vec<_> = surface_stack.iter().filter(|s| s.is_visible()).collect();

        // Use first visible surface's scene_key for batching
        let scene_key = if let Some(first) = visible_surfaces.first() {
            SceneKey::try_new(first.scene_key)
                .expect("RFC-HAL-081B violation: compositor provided scene_key = 0")
        } else {
            // No visible surfaces - use BASE as fallback
            SceneKey::BASE
        };

        self.batcher.begin_frame(scene_key);
        self.batcher.flatten_scene(&scene.root);
        let frame_batches = self.batcher.build_batches();

        // HAL_DEBUG_BG_PREPASS: Log scene and batch counts
        let rect_nodes = scene
            .root
            .iter()
            .filter(|n| {
                matches!(
                    n,
                    crate::core::scene::SceneNode::Rect(_)
                        | crate::core::scene::SceneNode::RoundedRect(_)
                )
            })
            .count();
        let path_count = frame_batches.paths.len();
        let text_prims = self
            .batcher
            .primitives()
            .iter()
            .filter(|p| matches!(p.data, crate::renderer::batcher::PrimitiveData::Text { .. }))
            .count();
        let bg_affecting_count = rect_nodes + path_count;

        if std::env::var("HAL_DEBUG_BG_PREPASS").is_ok() {
            let rect_prims = self
                .batcher
                .primitives()
                .iter()
                .filter(|p| matches!(p.data, crate::renderer::batcher::PrimitiveData::Rect { .. }))
                .count();
            eprintln!(
                "[BUILD_MULTI] scene_nodes={} rect_nodes={} paths={} primitives={} rect_prims={} text_prims={} batches={} bg_affecting={}",
                scene.root.len(),
                rect_nodes,
                path_count,
                self.batcher.primitives().len(),
                rect_prims,
                text_prims,
                frame_batches.batches.len(),
                bg_affecting_count
            );
        }

        // INV-BG-TEXT-COHERENCE: If text primitives exist, BG-affecting nodes must also exist.
        // Text rendering samples the BG prepass texture. If BG nodes are missing,
        // text will sample cleared/stale content → visual corruption.
        #[cfg(debug_assertions)]
        if text_prims > 0 && bg_affecting_count == 0 {
            panic!(
                "INV-BG-TEXT-COHERENCE: {} text primitives but {} BG-affecting nodes (rect_nodes={}, paths={}). \
                 Scene compile skipped BG content that text requires for LCD-AA sampling.",
                text_prims, bg_affecting_count, rect_nodes, path_count
            );
        }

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
