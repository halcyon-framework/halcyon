//! SPEC-HAL-084: DrawPlanBuilder — Build Phase Entry Point
//! SPEC-HAL-163: Extended for surface-scoped scene partitioning.
//!
//! This module owns the Build phase, producing DrawPlan from per-surface SceneGraphs.
//! It completely isolates scene consumption from the renderer.
//!
//! # Architectural Role
//!
//! ```text
//! HashMap<SurfaceId, SceneGraph>  ← SPEC-HAL-163: per-surface scenes
//!     ↓
//! DrawPlanBuilder::build_multi()  ← This module
//!     ↓
//! DrawPlan (CPU-only, no GPU, per-surface data)
//!     ↓
//! WgpuRenderer::compile_multi() + render_multi()
//! ```
//!
//! # Invariants
//!
//! - INV-RG-002: DrawPlanBuilder is the ONLY consumer of SceneGraph
//! - INV-SCENE-001: SceneGraphs are surface-scoped
//! - INV-SCENE-002: No cross-surface background/text dependency
//! - WgpuRenderer never imports or sees SceneGraph
//! - DrawPlan can be constructed without GPU initialization
//! - Batcher is owned here, not by renderer

use crate::compositor::{
    Contract, MultiSurfaceContract, SceneKey, SurfaceId, SurfaceStackSnapshot,
};
use crate::core::scene::{SceneGraph, SceneNode};
use crate::renderer::batcher::Batcher;
use crate::renderer::custom_render_prepare::CustomRenderPresentationBindings;
use crate::renderer::draw_plan::{DrawPlan, SurfaceSceneData};
use crate::renderer::mesh_cache::MeshCache;
use std::collections::HashMap;
use std::marker::PhantomData;

/// SPEC-HAL-163 / INV-BG-TEXT-COHERENCE: Recursively count BG-affecting
/// scene nodes (filled rects) on a surface, traversing into container
/// variants (Clip / Layer / Scroll). The flat top-level count missed
/// rects nested inside ClipNode / ScrollNode children, which produced
/// false BG-coherence violations when the canvas root was a ScrollArea.
fn count_bg_affecting(nodes: &[SceneNode]) -> usize {
    let mut count = 0;
    for node in nodes {
        match node {
            SceneNode::Rect(_) | SceneNode::RoundedRect(_) => count += 1,
            SceneNode::RetainedFragment(fragment) => {
                count += count_bg_affecting(&fragment.children)
            }
            SceneNode::Clip(clip) => count += count_bg_affecting(&clip.children),
            SceneNode::Layer(layer) => count += count_bg_affecting(&layer.children),
            SceneNode::Scroll(scroll) => count += count_bg_affecting(&scroll.children),
            _ => {}
        }
    }
    count
}

/// SPEC-HAL-084: Build phase entry point.
///
/// Owns the Batcher and produces DrawPlan from SceneGraph.
/// This is the sole consumer of scene data in the render pipeline.
///
/// # Contract Parameterization (SPEC-HAL-081B)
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
// SPEC-HAL-081B Multi-Surface Contract APIs (Production Path)
// ============================================================================

impl DrawPlanBuilder<MultiSurfaceContract> {
    /// Build a DrawPlan for multi-surface rendering (SPEC-HAL-081B + SPEC-HAL-163).
    ///
    /// # SPEC-HAL-163: Surface-Scoped Scene Partitioning
    ///
    /// Each surface has its own SceneGraph. This enforces:
    /// - INV-SCENE-001: SceneGraphs are surface-scoped
    /// - INV-SCENE-002: No cross-surface background/text dependency
    /// - INV-SCENE-004: Renderer never sees a mixed scene
    ///
    /// # Arguments
    ///
    /// * `surface_scenes` - Per-surface SceneGraphs (INV-SCENE-001)
    /// * `surface_stack` - Compositor surface stack with one or more surfaces
    ///
    /// # Panics (debug only)
    ///
    /// - INV-BG-TEXT-COHERENCE: If a surface has text but no background-affecting nodes
    pub fn build_multi<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> DrawPlan<MultiSurfaceContract>
    where
        F: Fn(SurfaceId) -> f32,
    {
        self.build_multi_impl(
            surface_scenes,
            surface_stack,
            mesh_cache,
            None,
            scale_factor_for_surface,
            current_frame,
        )
    }

    pub(crate) fn build_multi_with_presentation_bindings<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        presentation_bindings: &CustomRenderPresentationBindings,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> DrawPlan<MultiSurfaceContract>
    where
        F: Fn(SurfaceId) -> f32,
    {
        self.build_multi_impl(
            surface_scenes,
            surface_stack,
            mesh_cache,
            Some(presentation_bindings),
            scale_factor_for_surface,
            current_frame,
        )
    }

    fn build_multi_impl<F>(
        &mut self,
        surface_scenes: &HashMap<SurfaceId, SceneGraph>,
        surface_stack: SurfaceStackSnapshot<MultiSurfaceContract>,
        mesh_cache: &mut MeshCache,
        presentation_bindings: Option<&CustomRenderPresentationBindings>,
        scale_factor_for_surface: F,
        current_frame: u64,
    ) -> DrawPlan<MultiSurfaceContract>
    where
        F: Fn(SurfaceId) -> f32,
    {
        let mut surface_data = HashMap::new();

        // SPEC-HAL-163: Process each surface's scene independently
        // INV-SCENE-001: Each surface has exactly one SceneGraph
        // INV-SCENE-002: No cross-surface dependency
        for surface_desc in surface_stack.iter() {
            if !surface_desc.is_visible() {
                continue;
            }

            let surface_id = surface_desc.id;
            let scene_key = SceneKey::try_new(surface_desc.scene_key)
                .expect("SPEC-HAL-081B violation: compositor provided scene_key = 0");

            // Get the scene for this surface, or use empty scene
            // INV-SCENE-005: Empty surfaces are valid
            let scene = surface_scenes.get(&surface_id);

            // SPEC-HAL-163: Debug validation for missing surface scenes
            // A visible surface with no scene entry is legal (INV-SCENE-005) but suspicious.
            // This helps catch bugs where scene setup is incomplete.
            #[cfg(debug_assertions)]
            if scene.is_none() {
                tracing::debug!(
                    surface_id = ?surface_id.raw(),
                    "SPEC-HAL-163: Visible surface has no scene entry (INV-SCENE-005 allows this, but may indicate incomplete setup)"
                );
            }

            if let Some(scene) = scene {
                let scale_factor = scale_factor_for_surface(surface_id);
                // Process this surface's scene
                self.batcher.begin_frame(scene_key);
                if let Some(bindings) = presentation_bindings {
                    self.batcher.flatten_scene_for_surface(
                        &scene.root,
                        mesh_cache,
                        scale_factor,
                        current_frame,
                        surface_id,
                        bindings,
                    );
                } else {
                    self.batcher.flatten_scene(
                        &scene.root,
                        mesh_cache,
                        scale_factor,
                        current_frame,
                    );
                }
                let frame_batches = self.batcher.build_batches();

                // Count BG-affecting nodes for this surface (recursively —
                // INV-BG-TEXT-COHERENCE must also see rects nested inside
                // Clip / Layer / Scroll containers).
                let rect_nodes = count_bg_affecting(&scene.root);
                let path_count = frame_batches.paths.len();
                let text_prims = self
                    .batcher
                    .primitives()
                    .iter()
                    .filter(|p| {
                        matches!(p.data, crate::renderer::batcher::PrimitiveData::Text { .. })
                    })
                    .count();
                let sdf_rect_count = self
                    .batcher
                    .primitives()
                    .iter()
                    .filter(|p| {
                        matches!(
                            p.data,
                            crate::renderer::batcher::PrimitiveData::SdfRect { .. }
                        )
                    })
                    .count();
                let bg_affecting_count = rect_nodes + path_count + sdf_rect_count;

                // HAL_DEBUG_BG_PREPASS: Log per-surface scene and batch counts
                if std::env::var("HAL_DEBUG_BG_PREPASS").is_ok() {
                    let rect_prims = self
                        .batcher
                        .primitives()
                        .iter()
                        .filter(|p| {
                            matches!(p.data, crate::renderer::batcher::PrimitiveData::Rect { .. })
                        })
                        .count();
                    eprintln!(
                        "[BUILD_MULTI] surface={:?} scene_nodes={} rect_nodes={} paths={} primitives={} rect_prims={} text_prims={} batches={} bg_affecting={}",
                        surface_id.raw(),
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

                // INV-BG-TEXT-COHERENCE (per-surface): If text primitives exist in THIS surface,
                // BG-affecting nodes must also exist in THIS surface.
                // SPEC-HAL-163 INV-SCENE-002: No cross-surface background dependency.
                #[cfg(debug_assertions)]
                if text_prims > 0 && bg_affecting_count == 0 {
                    panic!(
                        "INV-BG-TEXT-COHERENCE (surface {:?}): {} text primitives but {} BG-affecting nodes. \
                         SPEC-HAL-163 INV-SCENE-002: Each surface must have its own background for text.",
                        surface_id.raw(),
                        text_prims,
                        bg_affecting_count
                    );
                }

                let primitives = self.batcher.primitives().to_vec();

                surface_data.insert(
                    surface_id,
                    SurfaceSceneData {
                        primitives,
                        path_draws: frame_batches.paths.clone(),
                        path_clips: frame_batches.path_clips.clone(),
                        batches: frame_batches.batches.clone(),
                        total_vertices: frame_batches.total_vertices,
                        total_indices: frame_batches.total_indices,
                        total_image_vertices: frame_batches.total_image_vertices,
                        total_image_indices: frame_batches.total_image_indices,
                        clear_color: scene.clear_color,
                    },
                );
            } else {
                // INV-SCENE-005: Empty surface is valid, just use default clear color
                surface_data.insert(
                    surface_id,
                    SurfaceSceneData {
                        primitives: Vec::new(),
                        path_draws: Vec::new(),
                        path_clips: Vec::new(),
                        batches: Vec::new(),
                        total_vertices: 0,
                        total_indices: 0,
                        total_image_vertices: 0,
                        total_image_indices: 0,
                        clear_color: crate::core::scene::Color::BLACK,
                    },
                );
            }
        }

        DrawPlan {
            surface_data,
            surface_stack,
        }
    }
}

impl<P: Contract> Default for DrawPlanBuilder<P> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::{Compositor, SceneKey};
    use crate::core::math::RectF;
    use crate::core::scene::{Color, SceneBuilder};
    use crate::renderer::batcher::PrimitiveData;
    use crate::renderer::custom_render_pass::CustomRenderAdmission;
    use crate::renderer::custom_render_prepare::{
        CustomRenderPresentationBindings, audit as preparation_audit,
    };
    use std::cell::RefCell;

    fn target_bound_scene(
        presentation_id: crate::renderer::CustomRenderPresentationId,
    ) -> SceneGraph {
        let mut scene = SceneBuilder::new();
        scene.push_target_bound_image(
            RectF::new(2.0, 3.0, 20.0, 12.0),
            presentation_id,
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            4,
            None,
        );
        scene.build()
    }

    fn image_texture_id(
        plan: &DrawPlan<MultiSurfaceContract>,
        surface_id: SurfaceId,
    ) -> Option<u64> {
        plan.surface_scene(surface_id)?
            .primitives
            .iter()
            .find_map(|primitive| match &primitive.data {
                PrimitiveData::Image { texture_id, .. } => Some(*texture_id),
                _ => None,
            })
    }

    #[test]
    fn build_multi_requests_scale_per_surface() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let base_id =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let child_id =
            compositor.create_surface(1, RectF::new(0.0, 0.0, 320.0, 200.0), SceneKey::new(42));

        let snapshot = compositor.snapshot_multi();
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(base_id, SceneGraph::new());
        surface_scenes.insert(child_id, SceneGraph::new());

        let seen = RefCell::new(Vec::new());
        let mut builder = DrawPlanBuilder::new();
        let _ = builder.build_multi(
            &surface_scenes,
            snapshot,
            &mut MeshCache::new(),
            |surface_id| {
                seen.borrow_mut().push(surface_id);
                1.0
            },
            0,
        );

        let seen = seen.into_inner();
        assert!(seen.contains(&base_id));
        assert!(seen.contains(&child_id));
    }

    #[test]
    fn target_bound_images_resolve_only_for_the_exact_surface_in_both_publication_orders() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let surface_a =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let surface_b =
            compositor.create_surface(1, RectF::new(0.0, 0.0, 320.0, 200.0), SceneKey::new(42));
        let admission = CustomRenderAdmission::for_test();
        let presentation_id = admission.presentation_id();
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(surface_a, target_bound_scene(presentation_id));
        surface_scenes.insert(surface_b, target_bound_scene(presentation_id));
        let mut bindings = CustomRenderPresentationBindings::default();
        let mut builder = DrawPlanBuilder::new();

        for publications in [
            [(surface_a, 10_001), (surface_b, 20_002)],
            [(surface_b, 20_002), (surface_a, 10_001)],
        ] {
            bindings.begin_frame();
            for (surface_id, texture_id) in publications {
                bindings
                    .publish_for_target(
                        surface_id,
                        presentation_id,
                        admission.presentation_binding(texture_id),
                    )
                    .unwrap();
            }
            let plan = builder.build_multi_with_presentation_bindings(
                &surface_scenes,
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                &bindings,
                |_| 1.0,
                0,
            );
            assert_eq!(image_texture_id(&plan, surface_a), Some(10_001));
            assert_eq!(image_texture_id(&plan, surface_b), Some(20_002));
        }

        bindings.begin_frame();
        bindings
            .publish_for_target(
                surface_a,
                presentation_id,
                admission.presentation_binding(30_003),
            )
            .unwrap();
        let plan = builder.build_multi_with_presentation_bindings(
            &surface_scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &bindings,
            |_| 1.0,
            1,
        );
        assert_eq!(image_texture_id(&plan, surface_a), Some(30_003));
        assert_eq!(image_texture_id(&plan, surface_b), None);

        bindings.begin_frame();
        let plan = builder.build_multi_with_presentation_bindings(
            &surface_scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &bindings,
            |_| 1.0,
            2,
        );
        assert_eq!(image_texture_id(&plan, surface_a), None);
        assert_eq!(image_texture_id(&plan, surface_b), None);
    }

    #[test]
    fn registered_images_keep_the_same_flattened_and_batched_path_without_binding_lookup() {
        let mut compositor = Compositor::new(RectF::new(0.0, 0.0, 800.0, 600.0));
        let surface =
            compositor.create_surface(0, RectF::new(0.0, 0.0, 800.0, 600.0), SceneKey::BASE);
        let mut scene = SceneBuilder::new();
        scene.push_image(
            RectF::new(2.0, 3.0, 20.0, 12.0),
            77_007,
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            4,
            None,
        );
        let mut surface_scenes = HashMap::new();
        surface_scenes.insert(surface, scene.build());

        let mut direct_builder = DrawPlanBuilder::new();
        let direct = direct_builder.build_multi(
            &surface_scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| 1.0,
            0,
        );
        let bindings = CustomRenderPresentationBindings::default();
        preparation_audit::reset();
        let mut bound_builder = DrawPlanBuilder::new();
        let bound = bound_builder.build_multi_with_presentation_bindings(
            &surface_scenes,
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            &bindings,
            |_| 1.0,
            0,
        );
        assert_eq!(preparation_audit::presentation_lookups(), 0);
        assert_eq!(image_texture_id(&direct, surface), Some(77_007));
        assert_eq!(image_texture_id(&bound, surface), Some(77_007));

        let direct = direct.surface_scene(surface).unwrap();
        let bound = bound.surface_scene(surface).unwrap();
        assert_eq!(direct.primitives.len(), bound.primitives.len());
        assert_eq!(direct.batches.len(), bound.batches.len());
        assert_eq!(direct.total_image_vertices, bound.total_image_vertices);
        assert_eq!(direct.total_image_indices, bound.total_image_indices);
        assert_eq!(direct.primitives[0].key, bound.primitives[0].key);
        assert_eq!(
            direct.primitives[0].order_key,
            bound.primitives[0].order_key
        );
        assert_eq!(direct.batches[0].key, bound.batches[0].key);
        assert_eq!(
            direct.batches[0].vertex_range.start,
            bound.batches[0].vertex_range.start
        );
        assert_eq!(
            direct.batches[0].vertex_range.count,
            bound.batches[0].vertex_range.count
        );
        assert_eq!(
            direct.batches[0].index_range.start,
            bound.batches[0].index_range.start
        );
        assert_eq!(
            direct.batches[0].index_range.count,
            bound.batches[0].index_range.count
        );
    }
}
